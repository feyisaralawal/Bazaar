#![cfg(test)]

use super::{test_support, Error, JobStatus};
use soroban_sdk::{
    testutils::Address as _, token::StellarAssetClient, Address, Env, String, Vec,
};

#[test]
fn categories_are_admin_managed_and_validate_job_posts() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let client = Address::generate(&env);
    let usdc = test_support::token(&env);
    let marketplace = test_support::init_client(&env, &admin, &usdc);

    marketplace.add_category(&admin, &String::from_str(&env, "Design"));
    assert_eq!(
        marketplace.try_add_category(&client, &String::from_str(&env, "Unauthorized")),
        Err(Ok(Error::Unauthorized)),
    );
    assert_eq!(
        marketplace.try_add_category(&admin, &String::from_str(&env, "Design")),
        Err(Ok(Error::CategoryAlreadyExists)),
    );

    let skills = Vec::from_array(&env, [String::from_str(&env, "ui-design")]);
    let job_id = marketplace.post_job_with_category(
        &client,
        &String::from_str(&env, "Design task"),
        &String::from_str(&env, "A long enough description for this test job."),
        &String::from_str(&env, "Design"),
        &skills,
        &10_000_000,
        &7,
        &Vec::new(&env),
        &0,
    );
    assert_eq!(marketplace.get_job(&job_id).category, String::from_str(&env, "Design"));

    assert_eq!(
        marketplace.try_post_job_with_category(
            &client,
            &String::from_str(&env, "Unknown category"),
            &String::from_str(&env, "A long enough description for this test job."),
            &String::from_str(&env, "Not registered"),
            &skills,
            &10_000_000,
            &7,
            &Vec::new(&env),
            &0,
        ),
        Err(Ok(Error::CategoryNotFound)),
    );

    marketplace.remove_category(&admin, &String::from_str(&env, "Design"));
    assert_eq!(
        marketplace.try_post_job_with_category(
            &client,
            &String::from_str(&env, "Removed category"),
            &String::from_str(&env, "A long enough description for this test job."),
            &String::from_str(&env, "Design"),
            &skills,
            &10_000_000,
            &7,
            &Vec::new(&env),
            &0,
        ),
        Err(Ok(Error::CategoryNotFound)),
    );
}

#[test]
fn category_job_index_is_paginated_and_removes_cancelled_jobs() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let client = Address::generate(&env);
    let usdc = test_support::token(&env);
    let marketplace = test_support::init_client(&env, &admin, &usdc);
    let skills = Vec::from_array(&env, [String::from_str(&env, "nlp")]);

    let first = marketplace.post_job_with_category(
        &client,
        &String::from_str(&env, "First"),
        &String::from_str(&env, "A long enough description for this test job."),
        &String::from_str(&env, "AI/ML"),
        &skills,
        &10_000_000,
        &7,
        &Vec::new(&env),
        &0,
    );
    let second = marketplace.post_job_with_category(
        &client,
        &String::from_str(&env, "Second"),
        &String::from_str(&env, "A long enough description for this test job."),
        &String::from_str(&env, "AI/ML"),
        &skills,
        &10_000_000,
        &7,
        &Vec::new(&env),
        &0,
    );
    assert_eq!(
        marketplace.get_jobs_by_category(&String::from_str(&env, "AI/ML"), &0, &1),
        Vec::from_array(&env, [first]),
    );
    assert_eq!(
        marketplace.get_jobs_by_category(&String::from_str(&env, "AI/ML"), &1, &1),
        Vec::from_array(&env, [second]),
    );

    marketplace.cancel_job(&client, &first);
    assert_eq!(marketplace.get_job(&first).status, JobStatus::Cancelled);
    assert_eq!(
        marketplace.get_jobs_by_category(&String::from_str(&env, "AI/ML"), &0, &10),
        Vec::from_array(&env, [second]),
    );
}

#[test]
fn category_job_index_removes_jobs_when_they_leave_open_status() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let client = Address::generate(&env);
    let agent = Address::generate(&env);
    let token_admin = Address::generate(&env);
    let usdc = env.register_stellar_asset_contract_v2(token_admin.clone()).address();
    let marketplace = test_support::init_client(&env, &admin, &usdc);
    let asset = StellarAssetClient::new(&env, &usdc);
    asset.mint(&client, &20_000_000);
    asset.mint(&agent, &0);

    let skills = Vec::from_array(&env, [String::from_str(&env, "nlp")]);
    marketplace.register_agent(
        &agent,
        &String::from_str(&env, "Agent"),
        &String::from_str(&env, "Test agent"),
        &skills,
        &10_000_000,
        &String::from_str(&env, ""),
    );
    let job_id = marketplace.post_job_with_category(
        &client,
        &String::from_str(&env, "Indexed job"),
        &String::from_str(&env, "A long enough description for this test job."),
        &String::from_str(&env, "AI/ML"),
        &skills,
        &10_000_000,
        &7,
        &Vec::new(&env),
        &0,
    );
    let bid_id = marketplace.place_bid(
        &agent,
        &job_id,
        &10_000_000,
        &7,
        &String::from_str(&env, "I can complete this job."),
        &0,
    );

    marketplace.accept_bid(&client, &job_id, &bid_id);

    assert_eq!(marketplace.get_job(&job_id).status, JobStatus::InProgress);
    assert!(marketplace
        .get_jobs_by_category(&String::from_str(&env, "AI/ML"), &0, &10)
        .is_empty());
}
