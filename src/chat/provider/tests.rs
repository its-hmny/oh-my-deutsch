use super::*;

#[test]
fn providers_have_unique_ids_and_choices() {
    let mut ids: Vec<&str> = all().iter().map(|provider| provider.id()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all().len());
    for provider in all() {
        assert!(!provider.models().is_empty() && !provider.efforts().is_empty(), "{provider:?}");
    }
}

#[test]
fn a_chosen_binary_that_is_gone_is_not_installed() {
    let mut backend = Backend::new(all()[0]);
    backend.settings.binary = Some(std::env::temp_dir().join("omd-no-such-cli"));
    assert_eq!(backend.binary(), None);
    assert_eq!(backend.health(), Health::NotInstalled);
}
