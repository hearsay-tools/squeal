//! Only a provider's proof of deletion or loss of access justifies dropping a record on wake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineGone(pub String);

impl std::fmt::Display for MachineGone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for MachineGone {}
