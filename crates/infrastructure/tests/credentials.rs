use handlescout_infrastructure::credentials::{Keychain, Stored, Vault};

struct Unavailable;

impl Keychain for Unavailable {
    fn get(&self, _: &str) -> Result<Option<String>, String> {
        Err("locked".into())
    }
    fn set(&self, _: &str, _: &str) -> Result<(), String> {
        Err("locked".into())
    }
    fn delete(&self, _: &str) -> Result<(), String> {
        Err("locked".into())
    }
}

#[test]
fn without_a_keychain_secrets_last_for_the_session_only() {
    let vault = Vault::new(Box::new(Unavailable));
    assert_eq!(vault.set("token", "abc"), Stored::SessionOnly);
    assert_eq!(
        vault.get("token"),
        Some(("abc".into(), Stored::SessionOnly))
    );
    assert_eq!(vault.delete("token"), Ok(()));
    assert_eq!(vault.get("token"), None);
}
