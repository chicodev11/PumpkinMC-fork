#[allow(clippy::wildcard_imports)]
use super::*;
use pumpkin_util::version::JavaMinecraftVersion;

impl PendingConnection {
    pub async fn handle_login_acknowledged(
        &mut self,
        server: &Server,
    ) -> Option<PacketHandlerResult> {
        debug!("Handling login acknowledgement");
        // Only valid once `CLoginSuccess` went out. Without this the claimed
        // profile from `SLoginStart` reaches the config phase, and from there the
        // play phase, without ever being authenticated.
        if !self.login_success_sent {
            self.kick(TextComponent::text("Unexpected login acknowledgement"))
                .await;
            return Some(PacketHandlerResult::Stop);
        }
        // 26.4 `applyConnectionOptions(loginFinishedPacketEnableOptions())`
        if let Some(compression) = self.pending_compression.take() {
            self.set_compression(&compression);
        }
        self.connection_state.store(ConnectionState::Config);
        self.send_packet_now(&server.get_branding()).await;

        if server.advanced_config.server_links.enabled {
            let mut links: Vec<Link> = Vec::new();

            let bug_report = &server.advanced_config.server_links.bug_report;
            if !bug_report.is_empty() {
                links.push(Link::new(Label::BuiltIn(LinkType::BugReport), bug_report));
            }

            let support = &server.advanced_config.server_links.support;
            if !support.is_empty() {
                links.push(Link::new(Label::BuiltIn(LinkType::Support), support));
            }

            let status = &server.advanced_config.server_links.status;
            if !status.is_empty() {
                links.push(Link::new(Label::BuiltIn(LinkType::Status), status));
            }

            let feedback = &server.advanced_config.server_links.feedback;
            if !feedback.is_empty() {
                links.push(Link::new(Label::BuiltIn(LinkType::Feedback), feedback));
            }

            let community = &server.advanced_config.server_links.community;
            if !community.is_empty() {
                links.push(Link::new(Label::BuiltIn(LinkType::Community), community));
            }

            let website = &server.advanced_config.server_links.website;
            if !website.is_empty() {
                links.push(Link::new(Label::BuiltIn(LinkType::Website), website));
            }

            let forums = &server.advanced_config.server_links.forums;
            if !forums.is_empty() {
                links.push(Link::new(Label::BuiltIn(LinkType::Forums), forums));
            }

            let news = &server.advanced_config.server_links.news;
            if !news.is_empty() {
                links.push(Link::new(Label::BuiltIn(LinkType::News), news));
            }

            let announcements = &server.advanced_config.server_links.announcements;
            if !announcements.is_empty() {
                links.push(Link::new(
                    Label::BuiltIn(LinkType::Announcements),
                    announcements,
                ));
            }

            for (key, value) in &server.advanced_config.server_links.custom {
                links.push(Link::new(
                    Label::TextComponent(TextComponent::text(key.clone()).into()),
                    value,
                ));
            }

            self.send_packet_now(&CConfigServerLinks::new(&links)).await;
        }

        self.start_known_packs(server).await;
        debug!("login acknowledged");
        None
    }

    /// Vanilla `addOptionalTasks`: the code of conduct, then the resource pack.
    pub async fn start_code_of_conduct(&mut self, server: &Server) {
        let language = self
            .config
            .as_ref()
            .map_or("en_us", |config| &config.locale);
        // Clients before 1.21.9 do not know the packet.
        let text = server
            .code_of_conduct
            .text(language)
            .filter(|_| self.version.load() >= JavaMinecraftVersion::V_1_21_9);
        if let Some(text) = text {
            self.configuration_task = ConfigurationTask::CodeOfConduct;
            self.send_packet_now(&CCodeOfConduct::new(text)).await;
        } else {
            self.start_resource_pack(server).await;
        }
    }

    pub async fn start_resource_pack(&mut self, server: &Server) {
        let pack = &server.advanced_config.resource_pack.java;
        if !pack.enabled {
            self.join_world().await;
            return;
        }
        // Vanilla `UUID.nameUUIDFromBytes` of the URL when no id is set.
        let id = Uuid::parse_str(&pack.id).unwrap_or_else(|_| {
            uuid::Builder::from_md5_bytes(md5::compute(&pack.url).0).into_uuid()
        });
        let prompt = (!pack.prompt_message.is_empty()).then(|| {
            serde_json::from_str(&pack.prompt_message).map_or_else(
                |_| TextComponent::text(pack.prompt_message.clone()),
                TextComponent,
            )
        });
        self.configuration_task = ConfigurationTask::ResourcePack;
        self.send_packet_now(&CConfigAddResourcePack::new(
            &id, &pack.url, &pack.sha1, pack.force, prompt,
        ))
        .await;
    }

    /// The last task: the client may enter the world.
    pub async fn join_world(&mut self) {
        self.configuration_task = ConfigurationTask::JoinWorld;
        self.send_packet_now(&CFinishConfig).await;
    }

    /// Starts the known packs exchange. Clients before 1.20.5 have no known packs, so
    /// the registries follow right away.
    pub async fn start_known_packs(&mut self, server: &Server) {
        if self.version.load() >= JavaMinecraftVersion::V_1_20_5 {
            self.send_known_packs(server).await;
        } else {
            let features = server.get_enabled_features();
            self.send_packet_now(&CFeatureFlags::new(&features)).await;
            self.handle_known_packs(server).await;
        }
    }

    pub async fn send_known_packs(&mut self, server: &Server) {
        let features = server.get_enabled_features();
        self.send_packet_now(&CFeatureFlags::new(&features)).await;
        let version_str = CURRENT_MC_VERSION.to_string();
        let loaded_packs = server.datapack_manager.get_loaded_packs();
        let known_packs = server.get_known_packs(&version_str, &loaded_packs);
        self.configuration_task = ConfigurationTask::SynchronizeRegistries;
        self.send_packet_now(&CKnownPacks::new(&known_packs)).await;
    }
}
