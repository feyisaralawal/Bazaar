#![cfg(test)]
use super::{test_support, Error};
use soroban_sdk::{testutils::Address as _, Address, BytesN, Env, String, Vec};

#[test]
fn submit_deliverable_unauthorized() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let agent = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    test_support::with_auth(&e, &admin, || {
        m.register_agent(
            &agent,
            &String::from_str(&e, "A"),
            &String::from_str(&e, "d"),
            &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
            &50_000_000,
            &String::from_str(&e, "ipfs://a"),
        )
        .unwrap();
    });
    test_support::with_auth(&e, &client, || {
        m.post_job(
            &client,
            &String::from_str(&e, "t"),
            &String::from_str(&e, "d"),
            &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
            &10_000_000,
            &7,
        )
        .unwrap();
    });
    let hash = BytesN::from_array(&e, &[1u8; 32]);

    // Right signer (agent) absent: client signs instead.
    let r = test_support::with_auth(&e, &client, || {
        m.try_submit_deliverable(&client, &job_id(&e, &m, &client), &0, &hash)
    });
    assert_eq!(r, Err(Ok(Error::Unauthorized)));

    // A different address signs.
    let other = Address::generate(&e);
    let r = test_support::with_auth(&e, &other, || {
        m.try_submit_deliverable(&other, &job_id(&e, &m, &client), &0, &hash)
    });
    assert_eq!(r, Err(Ok(Error::Unauthorized)));
}

#[test]
fn submit_deliverable_invalid_milestone_index() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let agent = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    test_support::with_auth(&e, &admin, || {
        m.register_agent(
            &agent,
            &String::from_str(&e, "A"),
            &String::from_str(&e, "d"),
            &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
            &50_000_000,
            &String::from_str(&e, "ipfs://a"),
        )
        .unwrap();
    });
    test_support::with_auth(&e, &client, || {
        m.post_job(
            &client,
            &String::from_str(&e, "t"),
            &String::from_str(&e, "d"),
            &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
            &10_000_000,
            &7,
        )
        .unwrap();
    });
    let hash = BytesN::from_array(&e, &[1u8; 32]);
    let id = job_id(&e, &m, &client);

    // Out-of-range milestone index is rejected.
    let r = test_support::with_auth(&e, &agent, || {
        m.try_submit_deliverable(&agent, &id, &1, &hash)
    });
    assert!(r.is_err());
}

#[test]
fn submit_deliverable_already_submitted_milestone() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let agent = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    test_support::with_auth(&e, &admin, || {
        m.register_agent(
            &agent,
            &String::from_str(&e, "A"),
            &String::from_str(&e, "d"),
            &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
            &50_000_000,
            &String::from_str(&e, "ipfs://a"),
        )
        .unwrap();
    });
    test_support::with_auth(&e, &client, || {
        m.post_job(
            &client,
            &String::from_str(&e, "t"),
            &String::from_str(&e, "d"),
            &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
            &10_000_000,
            &7,
        )
        .unwrap();
    });
    let hash = BytesN::from_array(&e, &[1u8; 32]);
    let id = job_id(&e, &m, &client);

    // First submission for milestone 0 succeeds.
    test_support::with_auth(&e, &agent, || {
        m.submit_deliverable(&agent, &id, &0, &hash)
    });

    // Second submission for the same milestone is rejected.
    let r = test_support::with_auth(&e, &agent, || {
        m.try_submit_deliverable(&agent, &id, &0, &hash)
    });
    assert!(r.is_err());
}

fn job_id(e: &Env, m: &super::AiAgentMarketplaceClient<'_>, client: &Address) -> u64 {
    let _ = (e, client);
    m.get_job_count()
}