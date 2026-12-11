use std::collections::HashMap;

use pumpkin_util::identifier::Identifier;

use crate::{
    ReadingError,
    ser::{NetworkReadExt, NetworkReadSliceExt},
};

/// The `minecraft:mod_list` payload (26.4): the mods a client reports, each with properties such
/// as its version. A vanilla client sends an empty list.
///
/// Clients send it as a custom payload, in the configuration or the play phase.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ModListPayload {
    pub entries: HashMap<Identifier, HashMap<Identifier, String>>,
}

impl ModListPayload {
    pub const CHANNEL: &'static str = "minecraft:mod_list";
    const MAX_MODS: usize = 8192;
    const MAX_PROPERTIES: usize = 32;
    const MAX_VALUE_LENGTH: usize = 128;

    pub fn read(mut data: &[u8]) -> Result<Self, ReadingError> {
        let read = &mut data;
        let entries = read_map(read, Self::MAX_MODS, |read| {
            read_map(read, Self::MAX_PROPERTIES, |read| {
                Ok(read
                    .get_str_bounded_borrowed(Self::MAX_VALUE_LENGTH)?
                    .to_string())
            })
        })?;
        if !read.is_empty() {
            return Err(ReadingError::TooLarge(format!(
                "{} extra bytes after the mod list",
                read.len()
            )));
        }
        Ok(Self { entries })
    }
}

/// Vanilla `ByteBufCodecs.map` with identifiers as keys.
fn read_map<V>(
    read: &mut &[u8],
    max: usize,
    mut value: impl FnMut(&mut &[u8]) -> Result<V, ReadingError>,
) -> Result<HashMap<Identifier, V>, ReadingError> {
    let count = usize::try_from(read.get_var_int()?.0)
        .map_err(|_| ReadingError::Message("negative map size".to_string()))?;
    if count > max {
        return Err(ReadingError::TooLarge(format!(
            "{count} elements exceeded max size of: {max}"
        )));
    }
    // The count is not trusted for the allocation: an entry takes at least two bytes.
    let mut map = HashMap::with_capacity(count.min(read.len() / 2));
    for _ in 0..count {
        let key = Identifier::parse(read.get_str_borrowed()?)
            .map_err(|e| ReadingError::Message(e.to_string()))?;
        map.insert(key, value(read)?);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{codec::var_int::VarInt, ser::NetworkWriteExt};

    fn payload(mods: &[(&str, &[(&str, &str)])]) -> Vec<u8> {
        let mut data = Vec::new();
        data.write_var_int(&VarInt(mods.len() as i32)).unwrap();
        for (id, properties) in mods {
            data.write_string(id).unwrap();
            data.write_var_int(&VarInt(properties.len() as i32))
                .unwrap();
            for (key, value) in *properties {
                data.write_string(key).unwrap();
                data.write_string(value).unwrap();
            }
        }
        data
    }

    #[test]
    fn reads_mods_and_their_properties() {
        let data = payload(&[("example:mod", &[("version", "1.2")]), ("other:mod", &[])]);
        let list = ModListPayload::read(&data).unwrap();
        assert_eq!(list.entries.len(), 2);
        let properties = &list.entries[&Identifier::parse("example:mod").unwrap()];
        assert_eq!(
            properties[&Identifier::parse("minecraft:version").unwrap()],
            "1.2"
        );
    }

    #[test]
    fn vanilla_clients_send_an_empty_list() {
        assert!(ModListPayload::read(&[0]).unwrap().entries.is_empty());
    }

    #[test]
    fn malformed_lists_are_refused() {
        let mut too_many = Vec::new();
        too_many.write_var_int(&VarInt(8193)).unwrap();
        assert!(ModListPayload::read(&too_many).is_err());

        let long_value = "x".repeat(129);
        let data = payload(&[("example:mod", &[("version", long_value.as_str())])]);
        assert!(ModListPayload::read(&data).is_err());

        let mut trailing = payload(&[]);
        trailing.push(0);
        assert!(ModListPayload::read(&trailing).is_err());
        assert!(ModListPayload::read(&payload(&[("Bad Id", &[])])).is_err());
    }
}
