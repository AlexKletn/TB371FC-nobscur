pub(crate) enum ConnectError {
    PasswordRequired,
    UnsupportedAuthentication,
    Failed(String),
}
