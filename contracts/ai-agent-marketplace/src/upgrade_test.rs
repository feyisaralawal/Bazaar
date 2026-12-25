//! Upgrade and migration tests for the AI Agent Marketplace contract.
//!
//! These tests verify that:
//! 1. A contract deployed with v1-shaped state can be upgraded to the current WASM.
//! 2. Every getter returns identical data before and after the upgrade.
//! 3. The migration hook is idempotent (calling it twice is a no-op).

extern crate std;

use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env, String, Vec,
};

use crate::{
    types::{
        Agent, AgentStatus, Bid, ClaimableBalance, Config, Escrow, EscrowStatus, Job,
        JobStatus, PlatformStats, Review,
    },
    AiAgentMarketplace, AiAgentMarketplaceClient,
};

use crate::test_support::*;

/// Snapshot of every getter's output, used to compare state before/after upgrade
/// and before/after a second migration invocation.
#[derive(Clone, Debug, PartialEq, Eq)]
struct StateSnapshot {
    config: Config,
    admin: Address,
    agent_count: u32,
    job_count: u32,
    bid_count: u32,
    escrow_count: u32,
    review_count: u32,
    platform_stats: PlatformStats,
    agents: Vec<Agent>,
    jobs: Vec<Job>,
    bids: Vec<Bid>,
    escrows: Vec<Escrow>,
    reviews: Vec<Review>,
    claimables: Vec<ClaimableBalance>,
}

/// Captures the output of every getter on the contract.
fn capture_snapshot(client: &AiAgentMarketplaceClient, env: &Env) -> StateSnapshot {
    let config = client.get_config();
    let admin = client.get_admin();
    let agent_count = client.get_agent_count();
    let job_count = client.get_job_count();
    let bid_count = client.get_bid_count();
    let escrow_count = client.get_escrow_count();
    let review_count = client.get_review_count();
    let platform_stats = client.get_platform_stats();

    let mut agents = Vec::new(env);
    for i in 0..agent_count {
        if let Some(agent) = client.try_get_agent(&i).ok().flatten() {
            agents.push_back(agent);
        }
    }

    let mut jobs = Vec::new(env);
    for i in 0..job_count {
        if let Some(job) = client.try_get_job(&i).ok().flatten() {
            jobs.push_back(job);
        }
    }

    let mut bids = Vec::new(env);
    for i in 0..bid_count {
        if let Some(bid) = client.try_get_bid(&i).ok().flatten() {
            bids.push_back(bid);
        }
    }

    let mut escrows = Vec::new(env);
    for i in 0..escrow_count {
        if let Some(escrow) = client.try_get_escrow(&i).ok().flatten() {
            escrows.push_back(escrow);
        }
    }

    let mut reviews = Vec::new(env);
    for i in 0..review_count {
        if let Some(review) = client.try_get_review(&i).ok().flatten() {
            reviews.push_back(review);
        }
    }

    let claimables = client.get_claimable_balances();

    StateSnapshot {
        config,
        admin,
        agent_count,
        job_count,
        bid_count,
        escrow_count,
        review_count,
        platform_stats,
        agents,
        jobs,
        bids,
        escrows,
        reviews,
        claimables,
    }
}

/// Populates representative state across all contract subsystems.
fn populate_state(
    env: &Env,
    client: &AiAgentMarketplaceClient,
    admin: &Address,
    token: &Address,
) {
    // Config
    let config = Config {
        admin: admin.clone(),
        fee_bps: 250,
        min_job_budget: 1_000,
        max_job_budget: 1_000_000,
        dispute_window: 86_400,
        token: token.clone(),
    };
    client.initialize(&config);

    // Agents
    let agent_owner_1 = Address::generate(env);
    let agent_owner_2 = Address::generate(env);
    let agent_1 = client.register_agent(
        &agent_owner_1,
        &String::from_str(env, "agent-one"),
        &String::from_str(env, "description one"),
        &String::from_str(env, "ipfs://agent-one"),
    );
    let agent_2 = client.register_agent(
        &agent_owner_2,
        &String::from_str(env, "agent-two"),
        &String::from_str(env, "description two"),
        &String::from_str(env, "ipfs://agent-two"),
    );

    // Jobs
    let client_owner = Address::generate(env);
    let job_1 = client.create_job(
        &client_owner,
        &String::from_str(env, "job one"),
        &String::from_str(env, "job one description"),
        &10_000,
        &agent_1,
    );
    let job_2 = client.create_job(
        &client_owner,
        &String::from_str(env, "job two"),
        &String::from_str(env, "job two description"),
        &20_000,
        &agent_2,
    );

    // Bids
    let bidder_1 = Address::generate(env);
    let bidder_2 = Address::generate(env);
    let bid_1 = client.place_bid(
        &bidder_1,
        &job_1,
        &9_500,
        &String::from_str(env, "bid one"),
    );
    let bid_2 = client.place_bid(
        &bidder_2,
        &job_2,
        &19_000,
        &String::from_str(env, "bid two"),
    );

    // Escrows
    let escrow_1 = client.create_escrow(&job_1, &bidder_1, &9_500);
    let escrow_2 = client.create_escrow(&job_2, &bidder_2, &19_000);

    // Reviews
    let review_1 = client.submit_review(
        &client_owner,
        &agent_1,
        &job_1,
        &5,
        &String::from_str(env, "great work"),
    );
    let review_2 = client.submit_review(
        &client_owner,
        &agent_2,
        &job_2,
        &4,
        &String::from_str(env, "good work"),
    );

    // Claimables
    let claimable_owner = Address::generate(env);
    client.add_claimable_balance(&claimable_owner, &5_000);

    // Touch counters/stats so they are non-trivial.
    let _ = (bid_1, bid_2, escrow_1, escrow_2, review_1, review_2);
}

/// Uploads the current contract WASM and returns its hash.
fn upload_current_wasm(env: &Env) -> BytesN<32> {
    let wasm = include_bytes!("../target/wasm32-unknown-unknown/release/ai_agent_marketplace.wasm");
    env.deployer().upload_contract_wasm(wasm.as_slice())
}

#[test]
fn test_upgrade_preserves_all_getters_and_migration_is_idempotent() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_700_000_000);

    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    // Deploy the current contract with v1-shaped state.
    let contract_id = env.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&env, &contract_id);

    populate_state(&env, &client, &admin, &token);

    // Capture every getter's output before the upgrade.
    let before = capture_snapshot(&client, &env);

    // Upload the current WASM and upgrade the contract in place.
    let wasm_hash = upload_current_wasm(&env);
    env.deployer()
        .update_current_contract_wasm(wasm_hash.clone());

    // Re-bind the client to the same contract id after upgrade.
    let client = AiAgentMarketplaceClient::new(&env, &contract_id);

    // All getters must return identical data after the upgrade.
    let after_upgrade = capture_snapshot(&client, &env);
    assert_eq!(
        before, after_upgrade,
        "getters must return identical data after upgrade"
    );

    // The version getter must report the current contract version.
    assert_eq!(
        client.version(),
        crate::CONTRACT_VERSION,
        "version() must return CONTRACT_VERSION"
    );
    assert_eq!(crate::CONTRACT_VERSION, 1);

    // Invoke the migration hook twice; the second call must be a no-op.
    client.migrate(&1);
    let after_first_migrate = capture_snapshot(&client, &env);
    assert_eq!(
        after_upgrade, after_first_migrate,
        "first migration must not alter observable state"
    );

    client.migrate(&1);
    let after_second_migrate = capture_snapshot(&client, &env);
    assert_eq!(
        after_first_migrate, after_second_migrate,
        "migration hook must be idempotent"
    );
}

#[test]
fn test_migration_hook_is_idempotent_on_fresh_state() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_700_000_000);

    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let contract_id = env.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&env, &contract_id);

    let config = Config {
        admin: admin.clone(),
        fee_bps: 100,
        min_job_budget: 500,
        max_job_budget: 500_000,
        dispute_window: 43_200,
        token: token.clone(),
    };
    client.initialize(&config);

    let baseline = capture_snapshot(&client, &env);

    assert_eq!(
        client.version(),
        crate::CONTRACT_VERSION,
        "version() must return CONTRACT_VERSION"
    );

    client.migrate(&1);
    let after_first = capture_snapshot(&client, &env);
    assert_eq!(baseline, after_first, "first migrate must be a no-op");

    client.migrate(&1);
    let after_second = capture_snapshot(&client, &env);
    assert_eq!(
        after_first, after_second,
        "second migrate must be a no-op (idempotent)"
    );
}

#[test]
fn test_migrate_is_admin_only() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_700_000_000);

    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    let contract_id = env.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(&env, &contract_id);

    let config = Config {
        admin: admin.clone(),
        fee_bps: 100,
        min_job_budget: 500,
        max_job_budget: 500_000,
        dispute_window: 43_200,
        token: token.clone(),
    };
    client.initialize(&config);

    // A non-admin caller must be rejected.
    let outsider = Address::generate(&env);
    let result = client
        .mock_auths(&[soroban_sdk::testutils::MockAuth {
            address: &outsider,
            invoke: &soroban_sdk::testutils::MockAuthInvoke {
                contract: &contract_id,
                fn_name: "migrate",
                args: (1u32,).into_val(&env),
                sub_invokes: &[],
            },
        }])
        .try_migrate(&1);
    assert!(result.is_err(), "non-admin migrate must be rejected");

    // The admin can still migrate afterwards.
    client.migrate(&1);
    assert_eq!(client.version(), crate::CONTRACT_VERSION);
}