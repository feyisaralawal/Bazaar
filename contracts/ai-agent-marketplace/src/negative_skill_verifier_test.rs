#![cfg(test)]

use soroban_sdk::{testutils::Events, vec, Address, Env, IntoVal, Symbol};

use crate::{
    contract::{AiAgentMarketplace, AiAgentMarketplaceClient},
    error::Error,
    test_support::{init_client, token},
};

#[test]
fn test_add_skill_verifier_non_admin_rejected() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let non_admin = Address::generate(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    let result = client.try_add_skill_verifier(&non_admin, &skill, &verifier);
    assert_eq!(result, Err(Ok(Error::Unauthorized)));

    // Verifier list must remain unchanged.
    assert!(!client.get_skill_verifiers(&skill).contains(&verifier));
}

#[test]
fn test_remove_skill_verifier_non_admin_rejected() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let non_admin = Address::generate(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    // Admin adds the verifier first.
    client.add_skill_verifier(&admin, &skill, &verifier);
    assert!(client.get_skill_verifiers(&skill).contains(&verifier));

    let result = client.try_remove_skill_verifier(&non_admin, &skill, &verifier);
    assert_eq!(result, Err(Ok(Error::Unauthorized)));

    // Verifier must still be a member.
    assert!(client.get_skill_verifiers(&skill).contains(&verifier));
}

#[test]
fn test_add_skill_verifier_twice_not_duplicated() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    client.add_skill_verifier(&admin, &skill, &verifier);
    assert_eq!(
        client.get_skill_verifiers(&skill),
        vec![&env, verifier.clone()]
    );

    // Adding the same verifier again must not duplicate the entry.
    let result = client.try_add_skill_verifier(&admin, &skill, &verifier);
    assert!(result.is_ok() || result == Err(Ok(Error::AlreadyVerifier)));

    let verifiers = client.get_skill_verifiers(&skill);
    assert_eq!(verifiers.len(), 1);
    assert_eq!(verifiers.get(0).unwrap(), verifier);
}

#[test]
fn test_remove_skill_verifier_not_member() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    // Removing a verifier that was never added must not succeed silently.
    let result = client.try_remove_skill_verifier(&admin, &skill, &verifier);
    assert_eq!(result, Err(Ok(Error::NotVerifier)));

    assert!(!client.get_skill_verifiers(&skill).contains(&verifier));
}

#[test]
fn test_add_skill_verifier_emits_event() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    client.add_skill_verifier(&admin, &skill, &verifier);

    let events = env.events().all();
    let expected = vec![
        &env,
        (
            client.address.clone(),
            (Symbol::new(&env, "verifier_added"), verifier.clone()).into_val(&env),
            verifier.clone().into_val(&env),
        ),
    ];
    assert_eq!(events, expected);
}

#[test]
fn test_demote_verifier_non_admin_rejected() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let non_admin = Address::generate(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    client.add_skill_verifier(&admin, &skill, &verifier);

    let result = client.try_demote_verifier(&non_admin, &skill, &verifier);
    assert_eq!(result, Err(Ok(Error::Unauthorized)));

    // Verifier must still be a member and not demoted.
    assert!(client.get_skill_verifiers(&skill).contains(&verifier));
    assert_eq!(client.get_verifier_revocation_count(&verifier), 0);
}

#[test]
fn test_demote_verifier_unknown_address() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let skill = Symbol::new(&env, "rust");
    let stranger = Address::generate(&env);

    // Demoting an address that was never a verifier must not succeed silently.
    let result = client.try_demote_verifier(&admin, &skill, &stranger);
    assert_eq!(result, Err(Ok(Error::NotVerifier)));

    assert!(!client.get_skill_verifiers(&skill).contains(&stranger));
    assert_eq!(client.get_verifier_revocation_count(&stranger), 0);
}

#[test]
fn test_verifier_revocation_count_getter() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    // Unknown verifier starts at zero.
    assert_eq!(client.get_verifier_revocation_count(&verifier), 0);

    client.add_skill_verifier(&admin, &skill, &verifier);
    assert_eq!(client.get_verifier_revocation_count(&verifier), 0);

    client.demote_verifier(&admin, &skill, &verifier);
    assert_eq!(client.get_verifier_revocation_count(&verifier), 1);

    // Re-adding and demoting again increments the counter.
    client.add_skill_verifier(&admin, &skill, &verifier);
    client.demote_verifier(&admin, &skill, &verifier);
    assert_eq!(client.get_verifier_revocation_count(&verifier), 2);
}

#[test]
fn test_demote_verifier_emits_event() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    client.add_skill_verifier(&admin, &skill, &verifier);
    client.demote_verifier(&admin, &skill, &verifier);

    let events = env.events().all();
    let expected = vec![
        &env,
        (
            client.address.clone(),
            (Symbol::new(&env, "verifier_demoted"), verifier.clone()).into_val(&env),
            verifier.clone().into_val(&env),
        ),
    ];
    assert_eq!(events, expected);
}

#[test]
fn test_remove_skill_verifier_emits_event() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = init_client(&env);
    let skill = Symbol::new(&env, "rust");
    let verifier = Address::generate(&env);

    client.add_skill_verifier(&admin, &skill, &verifier);
    client.remove_skill_verifier(&admin, &skill, &verifier);

    let events = env.events().all();
    let expected = vec![
        &env,
        (
            client.address.clone(),
            (Symbol::new(&env, "verifier_removed"), verifier.clone()).into_val(&env),
            verifier.clone().into_val(&env),
        ),
    ];
    assert_eq!(events, expected);
}