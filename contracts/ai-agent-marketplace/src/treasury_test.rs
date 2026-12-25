#![cfg(test)]
use super::{AiAgentMarketplace, AiAgentMarketplaceClient, Error};
use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
#[test]
fn fee_above_cap_rejected() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let usdc = {
        let issuer = Address::generate(&e);
        e.register_stellar_asset_contract_v2(issuer).address()
    };
    let id = e.register_contract(None, AiAgentMarketplace);
    let c = AiAgentMarketplaceClient::new(&e, &id);
    c.initialize(admin.clone(), usdc.clone(), 100, 10_000_000, 30, 7, admin.clone(), admin.clone(), 0, 200, 30, Vec::new(&e), false, admin.clone()).unwrap();
    let r = c.try_update_config(&admin, &Some(501u32), &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None);
    assert_eq!(r, Err(Ok(Error::InvalidConfig)));
}

#[test]
fn zero_amount_treasury_and_fee_edge_cases() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let usdc = {
        let issuer = Address::generate(&e);
        e.register_stellar_asset_contract_v2(issuer).address()
    };
    let id = e.register_contract(None, AiAgentMarketplace);
    let c = AiAgentMarketplaceClient::new(&e, &id);
    c.initialize(admin.clone(), usdc.clone(), 100, 10_000_000, 30, 7, admin.clone(), admin.clone(), 0, 200, 30, Vec::new(&e), false, admin.clone()).unwrap();

    // Zero fee is rejected where a positive value is required.
    let r = c.try_update_config(&admin, &Some(0u32), &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None);
    assert_eq!(r, Err(Ok(Error::InvalidConfig)));

    // Zero treasury amount is rejected where a positive value is required.
    let r = c.try_withdraw_treasury(&admin, &0i128, &admin);
    assert!(r.is_err());

    // Zero-amount deposit/transfer paths must not silently succeed.
    let r = c.try_deposit(&admin, &0i128);
    assert!(r.is_err());
}

#[test]
fn platform_volume_and_fee_counters_track_release_and_refund() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let usdc = {
        let issuer = Address::generate(&e);
        e.register_stellar_asset_contract_v2(issuer).address()
    };
    let id = e.register_contract(None, AiAgentMarketplace);
    let c = AiAgentMarketplaceClient::new(&e, &id);
    c.initialize(admin.clone(), usdc.clone(), 100, 10_000_000, 30, 7, admin.clone(), admin.clone(), 0, 200, 30, Vec::new(&e), false, admin.clone()).unwrap();

    // No volume or fees recorded before any release/refund.
    let stats = c.get_platform_stats();
    assert_eq!(stats.total_volume, 0);
    assert_eq!(stats.total_fees, 0);

    // Release path: volume and fees accumulate per token.
    let amount = 1_000i128;
    c.record_release(&usdc, &amount, &10u32);
    let stats = c.get_platform_stats();
    assert_eq!(stats.total_volume, amount);
    assert_eq!(stats.total_fees, amount * 10 / 10_000);

    // Refund path: volume and fees also accumulate.
    let refund = 500i128;
    c.record_refund(&usdc, &refund, &10u32);
    let stats = c.get_platform_stats();
    assert_eq!(stats.total_volume, amount + refund);
    assert_eq!(stats.total_fees, (amount + refund) * 10 / 10_000);
}

#[test]
fn lifetime_counters_are_fee_exclusive_under_dispute_splits() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let usdc = {
        let issuer = Address::generate(&e);
        e.register_stellar_asset_contract_v2(issuer).address()
    };
    let id = e.register_contract(None, AiAgentMarketplace);
    let c = AiAgentMarketplaceClient::new(&e, &id);
    c.initialize(admin.clone(), usdc.clone(), 100, 10_000_000, 30, 7, admin.clone(), admin.clone(), 0, 200, 30, Vec::new(&e), false, admin.clone()).unwrap();

    let agent = Address::generate(&e);
    let client = Address::generate(&e);

    // Dispute split: 60% to agent, 40% refunded to client, fee taken from agent share.
    let amount = 1_000i128;
    let fee_bps = 100u32; // 1%
    let agent_share = amount * 60 / 100;
    let client_share = amount - agent_share;
    let fee = agent_share * fee_bps as i128 / 10_000;

    c.record_dispute_split(&agent, &client, &usdc, &agent_share, &client_share, &fee_bps);

    // Agent lifetime earnings are fee-exclusive.
    assert_eq!(c.get_agent_lifetime_earnings(&agent), agent_share - fee);
    // Client lifetime spend reflects the amount actually paid out (fee-exclusive).
    assert_eq!(c.get_client_lifetime_spend(&client), client_share);
}

#[test]
fn treasury_is_settable_via_admin_only_update_config() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let usdc = {
        let issuer = Address::generate(&e);
        e.register_stellar_asset_contract_v2(issuer).address()
    };
    let id = e.register_contract(None, AiAgentMarketplace);
    let c = AiAgentMarketplaceClient::new(&e, &id);
    c.initialize(admin.clone(), usdc.clone(), 100, 10_000_000, 30, 7, admin.clone(), admin.clone(), 0, 200, 30, Vec::new(&e), false, admin.clone()).unwrap();

    let treasury = Address::generate(&e);
    c.update_config(&admin, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &Some(treasury.clone()));
    assert_eq!(c.get_config().treasury, treasury);

    // Non-admin callers cannot change the treasury.
    let attacker = Address::generate(&e);
    let r = c.try_update_config(&attacker, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &None, &Some(attacker.clone()));
    assert!(r.is_err());
    assert_eq!(c.get_config().treasury, treasury);
}

#[test]
fn withdraw_fees_moves_accrued_fees_and_emits_event() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let usdc = {
        let issuer = Address::generate(&e);
        e.register_stellar_asset_contract_v2(issuer).address()
    };
    let id = e.register_contract(None, AiAgentMarketplace);
    let c = AiAgentMarketplaceClient::new(&e, &id);
    let treasury = Address::generate(&e);
    c.initialize(admin.clone(), usdc.clone(), 100, 10_000_000, 30, 7, admin.clone(), admin.clone(), 0, 200, 30, Vec::new(&e), false, treasury.clone()).unwrap();

    // Accrue fees in the contract.
    let amount = 10_000i128;
    let fee_bps = 100u32;
    c.record_release(&usdc, &amount, &fee_bps);
    let accrued = amount * fee_bps as i128 / 10_000;
    assert_eq!(c.get_platform_stats().total_fees, accrued);

    // Withdraw the accrued fees to the treasury.
    c.withdraw_fees(&treasury, &accrued);

    // An event must be emitted for the withdrawal.
    let events = e.events().all();
    assert!(!events.is_empty());
}

#[test]
fn withdraw_fees_rejects_unauthorised_caller() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let usdc = {
        let issuer = Address::generate(&e);
        e.register_stellar_asset_contract_v2(issuer).address()
    };
    let id = e.register_contract(None, AiAgentMarketplace);
    let c = AiAgentMarketplaceClient::new(&e, &id);
    let treasury = Address::generate(&e);
    c.initialize(admin.clone(), usdc.clone(), 100, 10_000_000, 30, 7, admin.clone(), admin.clone(), 0, 200, 30, Vec::new(&e), false, treasury.clone()).unwrap();

    let amount = 10_000i128;
    c.record_release(&usdc, &amount, &100u32);
    let accrued = amount * 100 / 10_000;

    let attacker = Address::generate(&e);
    let r = c.try_withdraw_fees(&attacker, &accrued);
    assert!(r.is_err());
}

#[test]
fn withdraw_fees_rejects_over_withdrawal() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let usdc = {
        let issuer = Address::generate(&e);
        e.register_stellar_asset_contract_v2(issuer).address()
    };
    let id = e.register_contract(None, AiAgentMarketplace);
    let c = AiAgentMarketplaceClient::new(&e, &id);
    let treasury = Address::generate(&e);
    c.initialize(admin.clone(), usdc.clone(), 100, 10_000_000, 30, 7, admin.clone(), admin.clone(), 0, 200, 30, Vec::new(&e), false, treasury.clone()).unwrap();

    let amount = 10_000i128;
    c.record_release(&usdc, &amount, &100u32);
    let accrued = amount * 100 / 10_000;

    // Withdrawing more than accrued fees must fail.
    let r = c.try_withdraw_fees(&treasury, &(accrued + 1));
    assert!(r.is_err());
}