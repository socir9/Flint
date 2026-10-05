use serde::Deserialize;
use std::sync::OnceLock;
#[derive(Deserialize)]
pub struct Permission {
    pub key: String,
    pub bit: u64,
    pub label: String,
    pub group: String,
}
pub fn registry() -> &'static [Permission] {
    static REGISTRY: OnceLock<Vec<Permission>> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        #[derive(Deserialize)]
        struct Contract {
            permissions: Vec<Permission>,
        }
        serde_json::from_str::<Contract>(include_str!("../../../contracts/permissions.json"))
            .expect("checked-in permission contract")
            .permissions
    })
}
pub fn toggle(mask: u64, bit: u64) -> u64 {
    mask ^ bit
}
pub fn action(mask: u64, p: &Permission) -> String {
    format!(
        "{} {} ({})",
        if mask & p.bit == 0 { "Allow" } else { "Remove" },
        p.label,
        p.group
    )
}
pub fn actions(mask: u64) -> Vec<String> {
    registry().iter().map(|p| action(mask, p)).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_bits_are_unique_exact_and_toggling_preserves_unknown_bits() {
        let all = registry().iter().fold(0, |m, p| m | p.bit);
        assert_eq!(all, 1073758207);
        assert_eq!(registry().len(), 15);
        let mut unique = std::collections::HashSet::new();
        assert!(
            registry()
                .iter()
                .all(|p| unique.insert(p.bit) && p.bit.is_power_of_two())
        );
        let unknown = 1 << 20;
        assert_eq!(toggle(toggle(unknown | 1, 2), 2), unknown | 1);
    }
}
