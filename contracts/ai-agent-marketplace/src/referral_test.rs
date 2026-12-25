#![cfg(test)]

use super::{test_support, AiAgentMarketplace, Error};
use soroban_sdk::{
    testutils::Address as _,
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env, String, Vec,
};

#[test]
fn referral_fee_rounds_down_from_small_platform_fees() {
    let cases = [
        (1_i128, 5_000_u32, 0_i128),
        (2, 5_000, 1),
        (3, 3_333, 0),
        (4, 3_333, 1),
    ];

    for (platform_fee, share_bps, expected_referral) in cases {
        let referral = AiAgentMarketplace::calculate_referral_fee(platform_fee, share_bps);
        assert_eq!(referral, expected_referral);
        assert_eq!(referral + (platform_fee - referral), platform_fee);
    }
}

#[test]
fn referral_share_is_bounded_and_configurable() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let usdc = test_support::token(&env);
    let market = test_support::init_client(&env, &admin, &usdc);

    assert_eq!(
        market.try_set_referral_share_bps(&admin, &10_001),
        Err(Ok(Error::InvalidConfig))
    );

    market.set_referral_share_bps(&admin, &10_000);
    let config = match market.get_config() {
        Ok(config) => config,
        Err(_) => panic!("initialized config should be available"),
    };
    assert_eq!(config.referral_share_bps, 10_000);
}

#[test]
fn job_can_store_a_referrer() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let client = Address::generate(&env);
    let referrer = Address::generate(&env);
    let usdc = test_support::token(&env);
    let market = test_support::init_client(&env, &admin, &usdc);

    let job_id = market.post_job_with_referrer(
        &client,
        &String::from_str(&env, "Referral"),
        &String::from_str(&env, "Job with a referral"),
        &Vec::new(&env),
        &10_000_000,
        &7,
        &Vec::new(&env),
        &0,
        &referrer,
    );
    let job = match market.get_job(&job_id) {
        Ok(job) => job,
        Err(_) => panic!("posted job should be available"),
    };

    assert_eq!(job.referrer, Some(referrer));
}

#[test]
fn referral_payout_is_taken_only_from_the_platform_fee() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let client = Address::generate(&env);
    let agent = Address::generate(&env);
    let referrer = Address::generate(&env);
    let usdc = test_support::token(&env);
    let market = test_support::init_client(&env, &admin, &usdc);

    market.set_referral_share_bps(&admin, &5_000);

    let token_admin = StellarAssetClient::new(&env, &usdc);
    let token = TokenClient::new(&env, &usdc);
    let bid_amount = 5_000_000_i128;
    let platform_fee = bid_amount / 100;
    token_admin.mint(&client, &(bid_amount + platform_fee));
    token_admin.mint(&admin, &0);
    token_admin.mint(&agent, &0);
    token_admin.mint(&referrer, &0);

    market.register_agent(
        &agent,
        &String::from_str(&env, "Agent"),
        &String::from_str(&env, "Agent for referral test"),
        &Vec::new(&env),
        &10_000_000,
        &String::from_str(&env, "ipfs://agent"),
    );
    let job_id = market.post_job_with_referrer(
        &client,
        &String::from_str(&env, "Referral"),
        &String::from_str(&env, "Job with a referral"),
        &Vec::new(&env),
        &10_000_000,
        &7,
        &Vec::new(&env),
        &0,
        &referrer,
    );
    let bid_id = market.place_bid(
        &agent,
        &job_id,
        &bid_amount,
        &7,
        &String::from_str(&env, "Proposal"),
        &0,
    );

    market.accept_bid(&client, &job_id, &bid_id);

    let referral_fee = platform_fee / 2;
    let treasury_fee = platform_fee - referral_fee;
    assert_eq!(token.balance(&client), 0);
    assert_eq!(token.balance(&agent), 0);
    assert_eq!(token.balance(&referrer), referral_fee);
    assert_eq!(token.balance(&admin), treasury_fee);
    assert_eq!(referral_fee + treasury_fee, platform_fee);
    let escrow = match market.get_escrow_by_job(&job_id) {
        Ok(escrow) => escrow,
        Err(_) => panic!("accepted bid should create an escrow"),
    };
    assert_eq!(escrow.amount, bid_amount);
    let config = match market.get_config() {
        Ok(config) => config,
        Err(_) => panic!("initialized config should be available"),
    };
    assert_eq!(config.total_locked_escrow, bid_amount + platform_fee);
}
