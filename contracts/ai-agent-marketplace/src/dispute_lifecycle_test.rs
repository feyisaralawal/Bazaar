#![cfg(test)]

use soroban_sdk::{testutils::Address as _, token, Address, Env};

use crate::{
    dispute::{DisputeResolution, DisputeStatus},
    test_support::{
        create_escrow_with_funds, create_marketplace, register_token, setup_dispute,
        DISPUTE_FEE, DISPUTE_WINDOW,
    },
    MarketplaceContract, MarketplaceContractClient,
};

#[test]
fn raise_dispute_success_sets_status_disputed() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, escrow_id, _agent, _client_addr) = setup_dispute(&env);

    let status = client.get_dispute_status(&escrow_id);
    assert_eq!(status, DisputeStatus::Disputed);
}

#[test]
fn raise_dispute_twice_returns_already_disputed() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, escrow_id, _agent, client_addr) = setup_dispute(&env);

    let result = client.try_raise_dispute(&escrow_id, &client_addr, &soroban_sdk::String::from_str(&env, "second"));
    assert_eq!(result, Err(Ok(crate::Error::AlreadyDisputed)));
}

#[test]
fn raise_dispute_after_window_returns_dispute_window_expired() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, escrow_id, _agent, client_addr) = setup_dispute(&env);

    env.ledger().with_mut(|l| {
        l.timestamp += DISPUTE_WINDOW + 1;
    });

    let result = client.try_raise_dispute(&escrow_id, &client_addr, &soroban_sdk::String::from_str(&env, "late"));
    assert_eq!(result, Err(Ok(crate::Error::DisputeWindowExpired)));
}

#[test]
fn resolve_dispute_unauthorized_resolver_returns_error() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, escrow_id, _agent, _client_addr) = setup_dispute(&env);
    let stranger = Address::generate(&env);

    let result = client.try_resolve_dispute(
        &escrow_id,
        &stranger,
        &DisputeResolution::WinnerTakeAll { winner: crate::dispute::DisputeParty::Client },
    );
    assert_eq!(result, Err(Ok(crate::Error::UnauthorizedResolver)));
}

#[test]
fn resolve_dispute_twice_returns_dispute_resolved() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, escrow_id, _agent, _client_addr) = setup_dispute(&env);
    let resolver = client.get_admin();

    client.resolve_dispute(
        &escrow_id,
        &resolver,
        &DisputeResolution::WinnerTakeAll { winner: crate::dispute::DisputeParty::Client },
    );

    let result = client.try_resolve_dispute(
        &escrow_id,
        &resolver,
        &DisputeResolution::WinnerTakeAll { winner: crate::dispute::DisputeParty::Agent },
    );
    assert_eq!(result, Err(Ok(crate::Error::DisputeResolved)));
}

#[test]
fn resolve_dispute_winner_take_all_agent_balances() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, escrow_id, agent, _client_addr) = setup_dispute(&env);
    let resolver = client.get_admin();
    let token_addr = client.get_token(&escrow_id);
    let token_client = token::Client::new(&env, &token_addr);

    let escrow_amount = client.get_escrow_amount(&escrow_id);
    let treasury = client.get_treasury();
    let contract_addr = client.address.clone();

    let client_before = token_client.balance(&client.get_client(&escrow_id));
    let agent_before = token_client.balance(&agent);
    let treasury_before = token_client.balance(&treasury);
    let contract_before = token_client.balance(&contract_addr);

    client.resolve_dispute(
        &escrow_id,
        &resolver,
        &DisputeResolution::WinnerTakeAll { winner: crate::dispute::DisputeParty::Agent },
    );

    let fee = DISPUTE_FEE;
    let payout = escrow_amount - fee;

    assert_eq!(token_client.balance(&agent), agent_before + payout);
    assert_eq!(token_client.balance(&treasury), treasury_before + fee);
    assert_eq!(token_client.balance(&client.get_client(&escrow_id)), client_before);
    assert_eq!(token_client.balance(&contract_addr), contract_before - escrow_amount);
    assert_eq!(fee + payout, escrow_amount);
    assert_eq!(client.get_dispute_status(&escrow_id), DisputeStatus::Resolved);
}

#[test]
fn resolve_dispute_winner_take_all_client_balances() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, escrow_id, agent, client_addr) = setup_dispute(&env);
    let resolver = client.get_admin();
    let token_addr = client.get_token(&escrow_id);
    let token_client = token::Client::new(&env, &token_addr);

    let escrow_amount = client.get_escrow_amount(&escrow_id);
    let treasury = client.get_treasury();
    let contract_addr = client.address.clone();

    let client_before = token_client.balance(&client_addr);
    let agent_before = token_client.balance(&agent);
    let treasury_before = token_client.balance(&treasury);
    let contract_before = token_client.balance(&contract_addr);

    client.resolve_dispute(
        &escrow_id,
        &resolver,
        &DisputeResolution::WinnerTakeAll { winner: crate::dispute::DisputeParty::Client },
    );

    let fee = DISPUTE_FEE;
    let payout = escrow_amount - fee;

    assert_eq!(token_client.balance(&client_addr), client_before + payout);
    assert_eq!(token_client.balance(&agent), agent_before);
    assert_eq!(token_client.balance(&treasury), treasury_before + fee);
    assert_eq!(token_client.balance(&contract_addr), contract_before - escrow_amount);
    assert_eq!(fee + payout, escrow_amount);
    assert_eq!(client.get_dispute_status(&escrow_id), DisputeStatus::Resolved);
}

#[test]
fn resolve_dispute_split_balances() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, escrow_id, agent, client_addr) = setup_dispute(&env);
    let resolver = client.get_admin();
    let token_addr = client.get_token(&escrow_id);
    let token_client = token::Client::new(&env, &token_addr);

    let escrow_amount = client.get_escrow_amount(&escrow_id);
    let treasury = client.get_treasury();
    let contract_addr = client.address.clone();

    let client_before = token_client.balance(&client_addr);
    let agent_before = token_client.balance(&agent);
    let treasury_before = token_client.balance(&treasury);
    let contract_before = token_client.balance(&contract_addr);

    let agent_share = escrow_amount / 2;
    let client_share = escrow_amount - agent_share - DISPUTE_FEE;

    client.resolve_dispute(
        &escrow_id,
        &resolver,
        &DisputeResolution::Split { agent_share, client_share },
    );

    assert_eq!(token_client.balance(&agent), agent_before + agent_share);
    assert_eq!(token_client.balance(&client_addr), client_before + client_share);
    assert_eq!(token_client.balance(&treasury), treasury_before + DISPUTE_FEE);
    assert_eq!(token_client.balance(&contract_addr), contract_before - escrow_amount);
    assert_eq!(agent_share + client_share + DISPUTE_FEE, escrow_amount);
    assert_eq!(client.get_dispute_status(&escrow_id), DisputeStatus::Resolved);
}