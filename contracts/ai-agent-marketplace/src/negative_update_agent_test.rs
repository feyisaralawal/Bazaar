#![cfg(test)]
use super::{test_support, Error};
use soroban_sdk::{testutils::Address as _, Address, Env, String, Vec};

fn setup(e: &Env) -> (Address, Address, Address, super::ContractClient<'_>, Vec<String>) {
    let admin = Address::generate(e);
    let owner = Address::generate(e);
    let stranger = Address::generate(e);
    let usdc = test_support::token(e);
    let m = test_support::init_client(e, &admin, &usdc);
    let skills = Vec::from_array(e, [String::from_str(e, "nlp")]);
    test_support::register_agent_as(e, &m, &owner, &skills);
    (admin, owner, stranger, m, skills)
}

#[test]
fn update_agent_unauthorized() {
    let e = Env::default();
    let (_admin, _owner, stranger, m, skills) = setup(&e);
    let r = m.try_update_agent(&stranger, &String::from_str(&e, "X"), &String::from_str(&e, "y"), &skills, &50_000_000, &String::from_str(&e, "ipfs://b"));
    assert_eq!(r, Err(Ok(Error::Unauthorized)));
}

#[test]
fn update_agent_fails_without_owner_signer() {
    let e = Env::default();
    let (_admin, owner, _stranger, m, skills) = setup(&e);
    let r = test_support::without_auth(&e, || {
        m.try_update_agent(&owner, &String::from_str(&e, "A"), &String::from_str(&e, "d"), &skills, &50_000_000, &String::from_str(&e, "ipfs://b"))
    });
    assert!(r.is_err());
}

#[test]
fn update_agent_fails_with_different_signer() {
    let e = Env::default();
    let (_admin, owner, stranger, m, skills) = setup(&e);
    let r = test_support::with_signer(&e, &stranger, || {
        m.try_update_agent(&owner, &String::from_str(&e, "A"), &String::from_str(&e, "d"), &skills, &50_000_000, &String::from_str(&e, "ipfs://b"))
    });
    assert_eq!(r, Err(Ok(Error::Unauthorized)));
}

#[test]
fn update_agent_invalid_budget() {
    let e = Env::default();
    let (_admin, owner, _stranger, m, skills) = setup(&e);
    let r = test_support::with_signer(&e, &owner, || {
        m.try_update_agent(&owner, &String::from_str(&e, "A"), &String::from_str(&e, "d"), &skills, &1, &String::from_str(&e, "ipfs://a"))
    });
    assert_eq!(r, Err(Ok(Error::InvalidBudget)));
}

#[test]
fn update_agent_metadata_uri_unauthorized() {
    let e = Env::default();
    let (_admin, owner, stranger, m, skills) = setup(&e);
    let r = test_support::with_signer(&e, &stranger, || {
        m.try_update_agent(&owner, &String::from_str(&e, "A"), &String::from_str(&e, "d"), &skills, &50_000_000, &String::from_str(&e, "ipfs://b"))
    });
    assert_eq!(r, Err(Ok(Error::Unauthorized)));
}

#[test]
fn update_agent_metadata_uri_too_long() {
    let e = Env::default();
    let (_admin, owner, _stranger, m, skills) = setup(&e);
    let long_uri = String::from_str(&e, &"a".repeat(1024));
    let r = test_support::with_signer(&e, &owner, || {
        m.try_update_agent(&owner, &String::from_str(&e, "A"), &String::from_str(&e, "d"), &skills, &50_000_000, &long_uri)
    });
    assert!(r.is_err());
}