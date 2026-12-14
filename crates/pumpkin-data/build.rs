use std::fs::{self, File};
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};

const MC_VERSION: &str = "26.4";
const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .ok_or("Failed to resolve repository root directory")?;
    let assets_dir = repo_root.join("assets");
    let datapack_dir = assets_dir.join("datapack");
    let mc_data_dir = datapack_dir.join("data").join("minecraft");

    // Creating the datapack must not invalidate the build that generated it.
    println!(
        "cargo:rerun-if-changed={}",
        assets_dir.join("conventional_tags").display()
    );

    if mc_data_dir.is_dir() {
        copy_conventional_tags(&assets_dir, &datapack_dir);
        bundle_worldgen(&mc_data_dir)?;
        return Ok(());
    }

    println!(
        "cargo:warning=Vanilla datapack missing at {}. Downloading Minecraft {MC_VERSION} server jar...",
        mc_data_dir.display()
    );

    if let Err(e) = ensure_datapack(&assets_dir, MC_VERSION) {
        return Err(format!(
            "Failed to download and extract vanilla datapack: {e}\n\
             Please ensure you have an active internet connection or set PUMPKIN_MINECRAFT_SERVER_JAR\n\
             or manually place Minecraft {MC_VERSION} data in {}",
            mc_data_dir.display()
        )
        .into());
    }
    bundle_worldgen(&mc_data_dir)?;

    Ok(())
}

/// The vanilla worldgen registries the server compiles at runtime when data packs change
/// world generation (`pumpkin_world::generation::datapack`).
const BUNDLED_WORLDGEN: &[&str] = &[
    "density_function",
    "noise",
    "noise_settings",
    "material_rule",
    "material_condition",
    "feature",
    "placed_feature",
    "block_state_provider",
    "biome",
    "carver",
    "multi_noise_biome_source_parameter_list",
    "structure",
    "structure_set",
];

/// Writes the bundled registries as one compact JSON object to `OUT_DIR`:
/// `{"<registry>": {"<path>": <file>, ...}, ...}`, paths without the `minecraft:` namespace.
fn bundle_worldgen(mc_data_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let worldgen = mc_data_dir.join("worldgen");
    println!("cargo:rerun-if-changed={}", worldgen.display());
    let mut bundle = serde_json::Map::new();
    for registry in BUNDLED_WORLDGEN {
        let dir = worldgen.join(registry);
        let mut entries = serde_json::Map::new();
        collect_json(&dir, &dir, &mut entries)?;
        bundle.insert((*registry).to_string(), serde_json::Value::Object(entries));
    }
    let out = PathBuf::from(std::env::var("OUT_DIR")?).join("vanilla_worldgen.json");
    fs::write(
        out,
        serde_json::to_string(&serde_json::Value::Object(bundle))?,
    )?;
    Ok(())
}

fn collect_json(
    base: &Path,
    dir: &Path,
    entries: &mut serde_json::Map<String, serde_json::Value>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_json(base, &path, entries)?;
        } else if path.extension().is_some_and(|ext| ext == "json") {
            let name = path
                .strip_prefix(base)?
                .with_extension("")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
            entries.insert(name, value);
        }
    }
    Ok(())
}

fn copy_conventional_tags(assets_dir: &Path, datapack_dir: &Path) {
    let src = assets_dir.join("conventional_tags").join("data").join("c");
    let dst = datapack_dir.join("data").join("c");
    if src.is_dir() && !dst.is_dir() {
        let _ = copy_dir_all(&src, &dst);
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn ensure_datapack(assets_dir: &Path, version: &str) -> Result<(), Box<dyn std::error::Error>> {
    let datapack_dir = assets_dir.join("datapack");

    let jar_bytes = if let Ok(path) = std::env::var("PUMPKIN_MINECRAFT_SERVER_JAR") {
        let path = PathBuf::from(path);
        if path.is_file() {
            println!(
                "cargo:warning=Using local server jar from {}",
                path.display()
            );
            fs::read(&path)?
        } else {
            download_server_jar(version)?
        }
    } else {
        download_server_jar(version)?
    };

    println!("cargo:warning=Extracting datapack from server jar...");
    extract_datapack(&jar_bytes, version, &datapack_dir)?;
    copy_conventional_tags(assets_dir, &datapack_dir);
    println!("cargo:warning=Datapack extraction complete.");
    Ok(())
}

fn download_server_jar(version: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let client = reqwest::blocking::Client::builder()
        .user_agent("Pumpkin-Build/0.1.0")
        .build()?;

    println!("cargo:warning=Fetching version manifest from {MANIFEST_URL}...");
    let manifest: serde_json::Value = client.get(MANIFEST_URL).send()?.json()?;

    let version_entry = manifest["versions"]
        .as_array()
        .and_then(|arr| arr.iter().find(|v| v["id"].as_str() == Some(version)))
        .ok_or_else(|| format!("Minecraft version {version} not found in version manifest"))?;

    let package_url = version_entry["url"]
        .as_str()
        .ok_or("Version entry missing package url")?;

    println!("cargo:warning=Fetching version package metadata from {package_url}...");
    let pkg: serde_json::Value = client.get(package_url).send()?.json()?;

    let server_url = pkg["downloads"]["server"]["url"]
        .as_str()
        .ok_or("Package metadata missing server download url")?;

    println!("cargo:warning=Downloading server jar from {server_url}...");
    let resp = client.get(server_url).send()?;
    if !resp.status().is_success() {
        return Err(format!("Server jar download failed with status {}", resp.status()).into());
    }

    let bytes = resp.bytes()?.to_vec();
    Ok(bytes)
}

fn extract_datapack(
    server_jar_bytes: &[u8],
    version: &str,
    datapack_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let inner_bytes = {
        let mut outer_zip = zip::ZipArchive::new(Cursor::new(server_jar_bytes))?;
        let inner_jar_name = format!("META-INF/versions/{version}/server-{version}.jar");
        let mut inner_file = outer_zip.by_name(&inner_jar_name)?;
        let mut inner_bytes = Vec::with_capacity(inner_file.size() as usize);
        inner_file.read_to_end(&mut inner_bytes)?;
        inner_bytes
    };

    let mut inner_zip = zip::ZipArchive::new(Cursor::new(inner_bytes))?;
    fs::create_dir_all(datapack_dir)?;

    for i in 0..inner_zip.len() {
        let mut file = inner_zip.by_index(i)?;
        let name = file.name()?;
        if !name.starts_with("data/") {
            continue;
        }
        let outpath = datapack_dir.join(&*name);
        if file.is_dir() {
            fs::create_dir_all(&outpath)?;
        } else {
            if let Some(parent) = outpath.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut outfile = File::create(&outpath)?;
            io::copy(&mut file, &mut outfile)?;
        }
    }

    Ok(())
}
