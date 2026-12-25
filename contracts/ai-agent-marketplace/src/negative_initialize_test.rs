//! #144: Negative-path tests for `initialize`.
//! #56: Fee-bound tests for `initialize` and `update_config`.
//! #61: Admin and config tests (pause, update_config, verifiers).

#![cfg(test)]

use super::{
    test_support, AiAgentMarketplace, AiAgentMarketplaceClient, DataKey, Error, MAX_FEE_BPS,
};
use soroban_sdk::{testutils::Address as _, Address, Env, Vec};

#[test]
fn initialize_already_initialized_unchanged() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let before = market.get_config().platform_fee_bps;
    let result = test_support::with_auth(&e, &admin, || {
        market.try_initialize(
            &admin,
            &usdc,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert_eq!(result, Err(Ok(Error::AlreadyInitialized)));
    assert_eq!(market.get_config().platform_fee_bps, before);
}

#[test]
fn initialize_invalid_config_leaves_uninitialized() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::with_auth(&e, &admin, || {
        client.try_initialize(
            &admin,
            &usdc,
            &10_001,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert_eq!(result, Err(Ok(Error::InvalidConfig)));
    assert!(!e.storage().instance().has(&DataKey::Config));
}

#[test]
fn initialize_fails_without_admin_auth() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::without_auth(&e, || {
        client.try_initialize(
            &admin,
            &usdc,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_err());
    assert!(!e.storage().instance().has(&DataKey::Config));
}

#[test]
fn initialize_fails_with_wrong_signer() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let attacker = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::with_auth(&e, &attacker, || {
        client.try_initialize(
            &admin,
            &usdc,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_err());
    assert!(!e.storage().instance().has(&DataKey::Config));
}

// ---------------------------------------------------------------------------
// #56: Fee-bound tests for `initialize`
// ---------------------------------------------------------------------------

#[test]
fn initialize_platform_fee_bps_zero_accepted() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::with_auth(&e, &admin, || {
        client.try_initialize(
            &admin,
            &usdc,
            &0,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_ok());
    assert_eq!(client.get_config().platform_fee_bps, 0);
}

#[test]
fn initialize_platform_fee_bps_max_accepted() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::with_auth(&e, &admin, || {
        client.try_initialize(
            &admin,
            &usdc,
            &MAX_FEE_BPS,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_ok());
    assert_eq!(client.get_config().platform_fee_bps, MAX_FEE_BPS);
}

#[test]
fn initialize_platform_fee_bps_max_plus_one_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::with_auth(&e, &admin, || {
        client.try_initialize(
            &admin,
            &usdc,
            &(MAX_FEE_BPS + 1),
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert_eq!(result, Err(Ok(Error::InvalidConfig)));
    assert!(!e.storage().instance().has(&DataKey::Config));
}

#[test]
fn initialize_dispute_fee_bps_zero_accepted() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::with_auth(&e, &admin, || {
        client.try_initialize(
            &admin,
            &usdc,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &0,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_ok());
    assert_eq!(client.get_config().platform_fee_bps_dispute, 0);
}

#[test]
fn initialize_dispute_fee_bps_max_accepted() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::with_auth(&e, &admin, || {
        client.try_initialize(
            &admin,
            &usdc,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &MAX_FEE_BPS,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_ok());
    assert_eq!(client.get_config().platform_fee_bps_dispute, MAX_FEE_BPS);
}

#[test]
fn initialize_dispute_fee_bps_max_plus_one_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&e, &id);
    let result = test_support::with_auth(&e, &admin, || {
        client.try_initialize(
            &admin,
            &usdc,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &(MAX_FEE_BPS + 1),
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert_eq!(result, Err(Ok(Error::InvalidConfig)));
    assert!(!e.storage().instance().has(&DataKey::Config));
}

// ---------------------------------------------------------------------------
// #56: Fee-bound tests for `update_config`
// ---------------------------------------------------------------------------

#[test]
fn update_config_platform_fee_bps_zero_accepted() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let result = test_support::with_auth(&e, &admin, || {
        market.try_update_config(
            &admin,
            &0,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_ok());
    assert_eq!(market.get_config().platform_fee_bps, 0);
}

#[test]
fn update_config_platform_fee_bps_max_accepted() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let result = test_support::with_auth(&e, &admin, || {
        market.try_update_config(
            &admin,
            &MAX_FEE_BPS,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_ok());
    assert_eq!(market.get_config().platform_fee_bps, MAX_FEE_BPS);
}

#[test]
fn update_config_platform_fee_bps_max_plus_one_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let before = market.get_config().platform_fee_bps;
    let result = test_support::with_auth(&e, &admin, || {
        market.try_update_config(
            &admin,
            &(MAX_FEE_BPS + 1),
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &200,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert_eq!(result, Err(Ok(Error::InvalidConfig)));
    assert_eq!(market.get_config().platform_fee_bps, before);
}

#[test]
fn update_config_dispute_fee_bps_zero_accepted() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let result = test_support::with_auth(&e, &admin, || {
        market.try_update_config(
            &admin,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &0,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_ok());
    assert_eq!(market.get_config().platform_fee_bps_dispute, 0);
}

#[test]
fn update_config_dispute_fee_bps_max_accepted() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let result = test_support::with_auth(&e, &admin, || {
        market.try_update_config(
            &admin,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &MAX_FEE_BPS,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert!(result.is_ok());
    assert_eq!(market.get_config().platform_fee_bps_dispute, MAX_FEE_BPS);
}

#[test]
fn update_config_dispute_fee_bps_max_plus_one_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let before = market.get_config().platform_fee_bps_dispute;
    let result = test_support::with_auth(&e, &admin, || {
        market.try_update_config(
            &admin,
            &200,
            &10_000_000,
            &30,
            &7,
            &admin,
            &admin,
            &0,
            &(MAX_FEE_BPS + 1),
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert_eq!(result, Err(Ok(Error::InvalidConfig)));
    assert_eq!(market.get_config().platform_fee_bps_dispute, before);
}

// ---------------------------------------------------------------------------
// #61: Non-admin rejection tests for admin-only entrypoints
// ---------------------------------------------------------------------------

#[test]
fn update_config_non_admin_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let attacker = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let before = market.get_config();
    let result = test_support::with_auth(&e, &attacker, || {
        market.try_update_config(
            &attacker,
            &500,
            &10_000_000,
            &30,
            &7,
            &attacker,
            &attacker,
            &0,
            &500,
            &30,
            &Vec::new(&e),
            &false,
        )
    });
    assert_eq!(result, Err(Ok(Error::Unauthorized)));
    assert_eq!(market.get_config().platform_fee_bps, before.platform_fee_bps);
    assert_eq!(
        market.get_config().platform_fee_bps_dispute,
        before.platform_fee_bps_dispute
    );
}

#[test]
fn set_paused_non_admin_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let attacker = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let before = market.is_paused();
    let result = test_support::with_auth(&e, &attacker, || {
        market.try_set_paused(&attacker, &true)
    });
    assert_eq!(result, Err(Ok(Error::Unauthorized)));
    assert_eq!(market.is_paused(), before);
}

#[test]
fn add_skill_verifier_non_admin_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let attacker = Address::generate(&e);
    let verifier = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    let before = market.get_skill_verifiers();
    let result = test_support::with_auth(&e, &attacker, || {
        market.try_add_skill_verifier(&attacker, &verifier)
    });
    assert_eq!(result, Err(Ok(Error::Unauthorized)));
    assert_eq!(market.get_skill_verifiers(), before);
}

#[test]
fn remove_skill_verifier_non_admin_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let attacker = Address::generate(&e);
    let verifier = Address::generate(&e);
    let usdc = test_support::token(&e);
    let market = test_support::init_client(&e, &admin, &usdc);
    test_support::with_auth(&e, &admin, || {
        market.try_add_skill_verifier(&admin, &verifier)
    })
    .expect("admin can add verifier")
    .expect("add verifier succeeds");
    let before = market.get_skill_verifiers();
    let result = test_support::with_auth(&e, &attacker, || {
        market.try_remove_skill_verifier(&attacker, &verifier)
    });
    assert_eq!(result, Err(Ok(Error::Unauthorized)));
    assert_eq!(market.get_skill_verifiers(), before);
}