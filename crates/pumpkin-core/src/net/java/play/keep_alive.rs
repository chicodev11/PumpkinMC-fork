#[allow(clippy::wildcard_imports)]
use super::*;

impl JavaClient {
    /// Vanilla `ServerCommonPacketListenerImpl.handleKeepAlive`: only the reply to the pending
    /// challenge counts (latency = (3 * old + this) / 4); any other reply times the client out.
    pub fn handle_keep_alive(&self, player: &Player, keep_alive: &SKeepAlive) {
        if self.wait_for_keep_alive.load(Ordering::Relaxed)
            && keep_alive.keep_alive_id == self.keep_alive_id.load()
        {
            let ping = self.last_keep_alive_time.load().elapsed().as_millis() as u32;
            player.ping.store(
                (player.ping.load(Ordering::Relaxed) * 3 + ping) / 4,
                Ordering::Relaxed,
            );
            self.wait_for_keep_alive.store(false, Ordering::Relaxed);
        } else {
            debug!(
                "Unexpected keep alive id {} from player {}",
                keep_alive.keep_alive_id, player.gameprofile.name
            );
            self.try_kick(&pumpkin_macros::translate_cross!(
                translation::java::DISCONNECT_TIMEOUT,
                translation::bedrock::DISCONNECT_TIMEOUT
            ));
        }
    }
}
