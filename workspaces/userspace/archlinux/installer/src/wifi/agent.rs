use zbus::{fdo, message::Header, names::OwnedUniqueName, zvariant::ObjectPath};
use zeroize::Zeroizing;

pub(super) struct PasswordAgent {
    pub owner: OwnedUniqueName,
    pub network: String,
    pub passphrase: Zeroizing<String>,
}

#[zbus::interface(name = "net.connman.iwd.Agent")]
impl PasswordAgent {
    fn request_passphrase(
        &self,
        network: ObjectPath<'_>,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<String> {
        if header.sender().map(|sender| sender.as_str()) != Some(self.owner.as_str())
            || network.as_str() != self.network
        {
            return Err(fdo::Error::AccessDenied(
                "Unexpected Wi-Fi password request".into(),
            ));
        }
        Ok(self.passphrase.to_string())
    }

    fn cancel(&self, _reason: &str) {}
    fn release(&self) {}
}
