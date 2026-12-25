#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Events},
    token::StellarAssetClient,
    Address, Env, String, Vec,
};

use super::{AiAgentMarketplace, AiAgentMarketplaceClient};

/// Sensible defaults used by the shared fixture helpers.
pub const DEFAULT_PLATFORM_FEE_BPS: u32 = 100;
pub const DEFAULT_MIN_JOB_BUDGET: i128 = 10_000_000;
pub const DEFAULT_MAX_JOB_DEADLINE_DAYS: u32 = 30;
pub const DEFAULT_DISPUTE_WINDOW_DAYS: u32 = 7;
pub const DEFAULT_MIN_AGENT_REPUTATION_TO_BID: u32 = 0;
pub const DEFAULT_PLATFORM_FEE_BPS_DISPUTE: u32 = 200;
pub const DEFAULT_ESCROW_EXPIRY_DAYS: u32 = 30;
pub const DEFAULT_REQUIRE_SKILL_VERIFICATION: bool = false;
pub const DEFAULT_REQUIRE_CANONICAL_SKILLS: bool = false;
pub const DEFAULT_BOND_REQUIRED_ABOVE: i128 = i128::MAX;
pub const DEFAULT_BOND_COOLDOWN_SECONDS: u64 = 86_400;
pub const DEFAULT_SLASH_RATIO_BPS: u32 = 5_000;
pub const DEFAULT_RESOLVER_STAKE: i128 = 0;

/// Creates a fresh Stellar asset contract (USDC stand-in) and returns its address.
pub fn token(e: &Env) -> Address {
    let issuer = Address::generate(e);
    e.register_stellar_asset_contract_v2(issuer).address()
}

/// Creates a token and mints `amount` to `to`.
pub fn funded_token(e: &Env, to: &Address, amount: i128) -> Address {
    let token = token(e);
    mint(e, &token, to, amount);
    token
}

/// Mints `amount` of `token` to `to`.
pub fn mint(e: &Env, token: &Address, to: &Address, amount: i128) {
    StellarAssetClient::new(e, token).mint(to, &amount);
}

/// Registers the marketplace contract and initializes it with default config.
pub fn setup(e: &Env) -> (AiAgentMarketplaceClient<'_>, Address, Address) {
    let admin = Address::generate(e);
    let usdc = token(e);
    let client = init_client(e, &admin, &usdc);
    (client, admin, usdc)
}

/// Registers the marketplace contract and initializes it with default config,
/// using the supplied admin and token. The admin also acts as the treasury.
pub fn init_client(e: &Env, admin: &Address, usdc: &Address) -> AiAgentMarketplaceClient<'_> {
    init_client_with_treasury(e, admin, admin, usdc)
}

/// Registers the marketplace contract and initializes it with default config,
/// using the supplied admin, treasury and token.
pub fn init_client_with_treasury(
    e: &Env,
    admin: &Address,
    treasury: &Address,
    usdc: &Address,
) -> AiAgentMarketplaceClient<'_> {
    let id = e.register_contract(None, AiAgentMarketplace);
    let client = AiAgentMarketplaceClient::new(e, &id);
    client
        .initialize(
            admin,
            usdc,
            &DEFAULT_PLATFORM_FEE_BPS,
            &DEFAULT_MIN_JOB_BUDGET,
            &DEFAULT_MAX_JOB_DEADLINE_DAYS,
            &DEFAULT_DISPUTE_WINDOW_DAYS,
            admin,
            admin,
            &DEFAULT_MIN_AGENT_REPUTATION_TO_BID,
            &DEFAULT_PLATFORM_FEE_BPS_DISPUTE,
            &DEFAULT_ESCROW_EXPIRY_DAYS,
            &Vec::new(e),
            &DEFAULT_REQUIRE_SKILL_VERIFICATION,
        )
        .expect("initialize");
    // `initialize` only takes the "core" config; treasury, canonical-skill
    // enforcement, and bond/resolver policy are configured via their own
    // setters afterward (DEFAULT_REQUIRE_CANONICAL_SKILLS matches
    // `initialize`'s own hard-coded default, so no setter call is needed for
    // that one).
    if treasury != admin {
        set_treasury(&client, admin, treasury);
    }
    client
        .set_bond_config(
            admin,
            &DEFAULT_BOND_REQUIRED_ABOVE,
            &DEFAULT_SLASH_RATIO_BPS,
            &DEFAULT_BOND_COOLDOWN_SECONDS,
        )
        .expect("set_bond_config");
    client
        .set_resolver_min_stake(admin, &DEFAULT_RESOLVER_STAKE)
        .expect("set_resolver_min_stake");
    client
}

/// Updates the config's treasury address as admin.
pub fn set_treasury(
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    treasury: &Address,
) {
    let mut config = client.get_config();
    config.treasury = treasury.clone();
    client.update_config(admin, &config).expect("update_config");
}

/// Withdraws accrued fees to `treasury` as admin.
pub fn withdraw_fees(
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    treasury: &Address,
    amount: i128,
) {
    client
        .withdraw_fees(admin, treasury, &amount)
        .expect("withdraw_fees");
}

/// Proposes a transfer of `agent`'s ownership to `new_owner` as the current owner.
pub fn propose_agent_transfer(
    client: &AiAgentMarketplaceClient<'_>,
    agent: &Address,
    new_owner: &Address,
) {
    client
        .propose_agent_transfer(agent, new_owner)
        .expect("propose_agent_transfer");
}

/// Accepts a pending ownership transfer of `agent` as `new_owner`.
pub fn accept_agent_transfer(
    client: &AiAgentMarketplaceClient<'_>,
    agent: &Address,
    new_owner: &Address,
) {
    client
        .accept_agent_transfer(agent, new_owner)
        .expect("accept_agent_transfer");
}

/// Suspends `agent` as admin with the given reason hash.
pub fn suspend_agent(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    agent: &Address,
    reason: &str,
) {
    client
        .suspend_agent(admin, agent, &String::from_str(e, reason))
        .expect("suspend_agent");
}

/// Lifts a suspension on `agent` as admin.
pub fn unsuspend_agent(
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    agent: &Address,
) {
    client
        .unsuspend_agent(admin, agent)
        .expect("unsuspend_agent");
}

/// Updates an agent's metadata URI as the agent itself.
pub fn update_agent_metadata(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    agent: &Address,
    uri: &str,
) {
    client
        .update_agent_metadata(agent, &String::from_str(e, uri))
        .expect("update_agent_metadata");
}

/// Deposits `amount` of `usdc` as a bond for `agent`.
pub fn deposit_bond(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    agent: &Address,
    usdc: &Address,
    amount: i128,
) {
    mint(e, usdc, agent, amount);
    client
        .deposit_bond(agent, &amount)
        .expect("deposit_bond");
}

/// Requests withdrawal of `agent`'s bond.
pub fn withdraw_bond(
    client: &AiAgentMarketplaceClient<'_>,
    agent: &Address,
) -> i128 {
    client.withdraw_bond(agent).expect("withdraw_bond")
}

/// Reads the bond currently held for `agent`.
pub fn agent_bond(client: &AiAgentMarketplaceClient<'_>, agent: &Address) -> i128 {
    client.get_agent_bond(agent)
}

/// Adds `resolver` as a dispute resolver with the given stake as admin.
pub fn add_resolver(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    resolver: &Address,
    usdc: &Address,
    stake: i128,
) {
    if stake > 0 {
        mint(e, usdc, resolver, stake);
    }
    client
        .add_resolver(admin, resolver, &stake)
        .expect("add_resolver");
}

/// Removes `resolver` as admin, recording `reason`.
pub fn remove_resolver(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    resolver: &Address,
    reason: &str,
) {
    client
        .remove_resolver(admin, resolver, &String::from_str(e, reason))
        .expect("remove_resolver");
}

/// Reads the stake held for `resolver`.
pub fn resolver_stake(client: &AiAgentMarketplaceClient<'_>, resolver: &Address) -> i128 {
    client.get_resolver_stake(resolver)
}

/// Returns the number of open jobs indexed under `skill`.
pub fn open_jobs_by_skill_len(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    skill: &str,
) -> u32 {
    client
        .get_open_jobs_by_skill(&String::from_str(e, skill), &0, &100)
        .len()
}

/// Demotes `verifier` as admin, so attestations they signed stop counting for bid gating.
pub fn demote_verifier(
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    verifier: &Address,
) {
    client
        .demote_verifier(admin, verifier)
        .expect("demote_verifier");
}

/// Adds a canonical skill (with optional aliases) to the on-chain taxonomy as admin.
pub fn add_canonical_skill(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    skill: &str,
    aliases: &[&str],
) {
    let mut alias_vec = Vec::new(e);
    for alias in aliases {
        alias_vec.push_back(String::from_str(e, alias));
    }
    client
        .add_canonical_skill(admin, &String::from_str(e, skill), &alias_vec)
        .expect("add_canonical_skill");
}

/// Removes a canonical skill from the on-chain taxonomy as admin.
pub fn remove_canonical_skill(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    admin: &Address,
    skill: &str,
) {
    client
        .remove_canonical_skill(admin, &String::from_str(e, skill))
        .expect("remove_canonical_skill");
}

/// Reads the lifetime earnings counter for `agent`.
pub fn agent_lifetime_earnings(client: &AiAgentMarketplaceClient<'_>, agent: &Address) -> i128 {
    client.get_agent_lifetime_earnings(agent)
}

/// Reads the lifetime spend counter for `client_addr`.
pub fn client_lifetime_spend(client: &AiAgentMarketplaceClient<'_>, client_addr: &Address) -> i128 {
    client.get_client_lifetime_spend(client_addr)
}

/// Reads the cumulative platform volume for `token`.
pub fn token_volume(client: &AiAgentMarketplaceClient<'_>, token: &Address) -> i128 {
    client.get_token_volume(token)
}

/// Reads the cumulative platform fees collected for `token`.
pub fn token_fees(client: &AiAgentMarketplaceClient<'_>, token: &Address) -> i128 {
    client.get_token_fees(token)
}

/// Reads the revocation counter for `verifier`.
pub fn verifier_revocations(client: &AiAgentMarketplaceClient<'_>, verifier: &Address) -> u32 {
    client.get_verifier_revocations(verifier)
}

/// Registers an agent with a default name/description and returns its address.
pub fn register_agent(e: &Env, client: &AiAgentMarketplaceClient<'_>) -> Address {
    let agent = Address::generate(e);
    client
        .register_agent(
            &agent,
            &String::from_str(e, "agent"),
            &String::from_str(e, "test agent"),
            &Vec::new(e),
        )
        .expect("register_agent");
    agent
}

/// Posts a job funded by `client_addr` with default title/description and returns its id.
pub fn post_job(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    client_addr: &Address,
    usdc: &Address,
    budget: i128,
) -> u64 {
    mint(e, usdc, client_addr, budget);
    client
        .post_job(
            client_addr,
            &String::from_str(e, "job"),
            &String::from_str(e, "test job"),
            &budget,
            &DEFAULT_MAX_JOB_DEADLINE_DAYS,
            &Vec::new(e),
        )
        .expect("post_job")
}

/// Places a bid on `job_id` from `agent` with the given amount and returns the bid id.
pub fn place_bid(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    job_id: u64,
    agent: &Address,
    amount: i128,
) -> u64 {
    client
        .place_bid(
            &job_id,
            agent,
            &amount,
            &DEFAULT_MAX_JOB_DEADLINE_DAYS,
            &String::from_str(e, "bid"),
        )
        .expect("place_bid")
}

/// Accepts `bid_id` on `job_id` as `client_addr`.
pub fn accept_bid(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    job_id: u64,
    bid_id: u64,
    client_addr: &Address,
) {
    client
        .accept_bid(&job_id, &bid_id, client_addr)
        .expect("accept_bid");
}

/// Snapshot of all relevant contract getters, used to assert state is untouched
/// by failed calls and preserved across upgrades.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateSnapshot {
    pub config: super::Config,
    pub job_counter: u64,
    pub bid_counter: u64,
    pub platform_stats: super::PlatformStats,
    pub jobs: Vec<super::Job>,
    pub bids: Vec<super::Bid>,
    pub escrows: Vec<super::Escrow>,
    pub agents: Vec<super::Agent>,
    pub reviews: Vec<super::Review>,
    pub claimables: Vec<(Address, i128)>,
    pub denylist: Vec<Address>,
    pub paused: bool,
    pub bonds: Vec<(Address, i128)>,
    pub resolver_stakes: Vec<(Address, i128)>,
}

/// Captures all relevant getters into a comparable snapshot.
pub fn snapshot_state(
    e: &Env,
    client: &AiAgentMarketplaceClient<'_>,
    job_ids: &[u64],
    bid_ids: &[u64],
    agents: &[Address],
    clients: &[Address],
) -> StateSnapshot {
    let mut jobs = Vec::new(e);
    for id in job_ids {
        if let Ok(job) = client.try_get_job(id) {
            if let Some(job) = job {
                jobs.push_back(job);
            }
        }
    }

    let mut bids = Vec::new(e);
    for id in bid_ids {
        if let Ok(bid) = client.try_get_bid(id) {
            if let Some(bid) = bid {
                bids.push_back(bid);
            }
        }
    }

    let mut escrows = Vec::new(e);
    for id in job_ids {
        if let Ok(escrow) = client.try_get_escrow(id) {
            if let Some(escrow) = escrow {
                escrows.push_back(escrow);
            }
        }
    }

    let mut agent_states = Vec::new(e);
    for agent in agents {
        if let Ok(state) = client.try_get_agent(agent) {
            if let Some(state) = state {
                agent_states.push_back(state);
            }
        }
    }

    let mut reviews = Vec::new(e);
    for id in job_ids {
        if let Ok(review) = client.try_get_review(id) {
            if let Some(review) = review {
                reviews.push_back(review);
            }
        }
    }

    let mut claimables = Vec::new(e);
    for addr in clients.iter().chain(agents.iter()) {
        if let Ok(amount) = client.try_get_claimable(addr) {
            claimables.push_back((addr.clone(), amount));
        }
    }

    let mut denylist = Vec::new(e);
    for addr in clients.iter().chain(agents.iter()) {
        if let Ok(denied) = client.try_is_denied(addr) {
            if denied {
                denylist.push_back(addr.clone());
            }
        }
    }

    let mut bonds = Vec::new(e);
    for agent in agents {
        if let Ok(amount) = client.try_get_agent_bond(agent) {
            bonds.push_back((agent.clone(), amount));
        }
    }

    let mut resolver_stakes = Vec::new(e);
    for addr in clients.iter().chain(agents.iter()) {
        if let Ok(stake) = client.try_get_resolver_stake(addr) {
            resolver_stakes.push_back((addr.clone(), stake));
        }
    }

    StateSnapshot {
        config: client.get_config(),
        job_counter: client.get_job_counter(),
        bid_counter: client.get_bid_counter(),
        platform_stats: client.get_platform_stats(),
        jobs,
        bids,
        escrows,
        agents: agent_states,
        reviews,
        claimables,
        denylist,
        paused: client.is_paused(),
        bonds,
        resolver_stakes,
    }
}

/// Returns the number of events emitted by the contract so far.
pub fn event_count(e: &Env) -> usize {
    e.events().all().len()
}

/// Advances the ledger sequence and timestamp past the given deadline (in seconds).
pub fn advance_past_deadline(e: &Env, deadline: u64) {
    let now = e.ledger().timestamp();
    let target = if deadline >= now { deadline + 1 } else { now + 1 };
    e.ledger().with_mut(|li| {
        li.timestamp = target;
        li.sequence_number = li.sequence_number.saturating_add(1);
    });
}

/// Advances the ledger by `seconds` from the current timestamp.
pub fn advance_time(e: &Env, seconds: u64) {
    e.ledger().with_mut(|li| {
        li.timestamp = li.timestamp.saturating_add(seconds);
        li.sequence_number = li.sequence_number.saturating_add(1);
    });
}

/// Returns the contract's balance of `usdc`.
pub fn contract_token_balance(e: &Env, usdc: &Address, contract: &Address) -> i128 {
    soroban_sdk::token::TokenClient::new(e, usdc).balance(contract)
}

/// Returns the balance of `usdc` held by `addr`.
pub fn token_balance(e: &Env, usdc: &Address, addr: &Address) -> i128 {
    soroban_sdk::token::TokenClient::new(e, usdc).balance(addr)
}

/// Computes the expected contract token balance: the sum of all live escrows
/// (funded, not yet released/refunded) plus accrued platform fees.
///
/// `live_escrow_amounts` should contain the amounts still held in escrow for
/// every job that has not been settled, and `accrued_fees` the total fees
/// accrued by the contract (e.g. `platform_stats.total_fees`).
pub fn expected_solvency_balance(live_escrow_amounts: &[i128], accrued_fees: i128) -> i128 {
    let mut total: i128 = accrued_fees;
    for amount in live_escrow_amounts {
        total += *amount;
    }
    total
}

/// Asserts the core solvency invariant: the contract's token balance equals the
/// sum of live escrows plus accrued fees.
pub fn assert_solvency(
    e: &Env,
    usdc: &Address,
    contract: &Address,
    live_escrow_amounts: &[i128],
    accrued_fees: i128,
) {
    let actual = contract_token_balance(e, usdc, contract);
    let expected = expected_solvency_balance(live_escrow_amounts, accrued_fees);
    assert_eq!(
        actual, expected,
        "solvency invariant violated: contract balance {} != escrows+fees {}",
        actual, expected
    );
}

/// A single entry in the event schema table.
///
/// `name` is the human-readable event name used in docs, `topic` is the
/// symbol emitted as the first topic, and `payload` is the tuple type
/// signature of the event data (as rendered by `soroban_sdk::Val`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventSchema {
    pub name: &'static str,
    pub topic: &'static str,
    pub payload: &'static str,
}

/// Single source of truth for every event emitted by the contract.
///
/// Golden tests in `test.rs` assert that each emitted event matches its entry
/// here, and `docs/events.md` is generated from this same table.
pub const EVENT_SCHEMA: &[EventSchema] = &[
    EventSchema {
        name: "Initialized",
        topic: "init",
        payload: "(admin: Address, usdc: Address, platform_fee_bps: u32)",
    },
    EventSchema {
        name: "ConfigUpdated",
        topic: "config",
        payload: "(admin: Address, platform_fee_bps: u32, min_job_budget: i128)",
    },
    EventSchema {
        name: "Paused",
        topic: "paused",
        payload: "(admin: Address, paused: bool)",
    },
    EventSchema {
        name: "AgentRegistered",
        topic: "agent_reg",
        payload: "(agent: Address, name: String, skills: Vec<String>)",
    },
    EventSchema {
        name: "AgentUpdated",
        topic: "agent_upd",
        payload: "(agent: Address, name: String, skills: Vec<String>)",
    },
    EventSchema {
        name: "JobPosted",
        topic: "job_post",
        payload: "(job_id: u64, client: Address, budget: i128)",
    },
    EventSchema {
        name: "JobCancelled",
        topic: "job_cancel",
        payload: "(job_id: u64, client: Address)",
    },
    EventSchema {
        name: "BidPlaced",
        topic: "bid_place",
        payload: "(bid_id: u64, job_id: u64, agent: Address, amount: i128)",
    },
    EventSchema {
        name: "BidWithdrawn",
        topic: "bid_withdraw",
        payload: "(bid_id: u64, job_id: u64, agent: Address)",
    },
    EventSchema {
        name: "BidAccepted",
        topic: "bid_accept",
        payload: "(job_id: u64, bid_id: u64, agent: Address, amount: i128)",
    },
    EventSchema {
        name: "WorkSubmitted",
        topic: "work_submit",
        payload: "(job_id: u64, agent: Address, deliverable: String)",
    },
    EventSchema {
        name: "WorkApproved",
        topic: "work_approve",
        payload: "(job_id: u64, client: Address, agent: Address, amount: i128)",
    },
    EventSchema {
        name: "DisputeOpened",
        topic: "dispute_open",
        payload: "(job_id: u64, opener: Address, reason: String)",
    },
    EventSchema {
        name: "DisputeResolved",
        topic: "dispute_res",
        payload: "(job_id: u64, resolver: Address, agent_amount: i128, client_amount: i128)",
    },
    EventSchema {
        name: "ReviewSubmitted",
        topic: "review",
        payload: "(job_id: u64, reviewer: Address, reviewee: Address, rating: u32)",
    },
    EventSchema {
        name: "EscrowReleased",
        topic: "escrow_rel",
        payload: "(job_id: u64, agent: Address, amount: i128, fee: i128)",
    },
    EventSchema {
        name: "EscrowRefunded",
        topic: "escrow_ref",
        payload: "(job_id: u64, client: Address, amount: i128)",
    },
    EventSchema {
        name: "Claimed",
        topic: "claim",
        payload: "(recipient: Address, amount: i128)",
    },
    EventSchema {
        name: "VerifierAttested",
        topic: "attest",
        payload: "(verifier: Address, agent: Address, skill: String)",
    },
    EventSchema {
        name: "VerifierRevoked",
        topic: "revoke",
        payload: "(verifier: Address, agent: Address, skill: String)",
    },
    EventSchema {
        name: "VerifierDemoted",
        topic: "demote",
        payload: "(admin: Address, verifier: Address)",
    },
    EventSchema {
        name: "SkillAdded",
        topic: "skill_add",
        payload: "(admin: Address, skill: String, aliases: Vec<String>)",
    },
    EventSchema {
        name: "SkillRemoved",
        topic: "skill_rm",
        payload: "(admin: Address, skill: String)",
    },
    EventSchema {
        name: "AddressDenied",
        topic: "deny",
        payload: "(admin: Address, addr: Address)",
    },
    EventSchema {
        name: "AddressAllowed",
        topic: "allow",
        payload: "(admin: Address, addr: Address)",
    },
];

/// Looks up the schema entry for an event topic symbol.
pub fn event_schema_for_topic(topic: &str) -> Option<&'static EventSchema> {
    EVENT_SCHEMA.iter().find(|entry| entry.topic == topic)
}

/// Looks up the schema entry for an event name.
pub fn event_schema_for_name(name: &str) -> Option<&'static EventSchema> {
    EVENT_SCHEMA.iter().find(|entry| entry.name == name)
}

/// Asserts that a captured event's topics and payload shape match the schema
/// table entry for `expected_topic`.
///
/// `topics` is the full topic list of the captured event (the first entry is
/// expected to be the event symbol), and `payload_arity` is the number of
/// elements in the event data tuple.
pub fn assert_event_schema(
    expected_topic: &str,
    topics: &[soroban_sdk::Val],
    payload_arity: usize,
) {
    let entry = event_schema_for_topic(expected_topic)
        .unwrap_or_else(|| panic!("event topic `{}` missing from EVENT_SCHEMA", expected_topic));

    assert!(
        !topics.is_empty(),
        "event `{}` emitted with no topics",
        entry.name
    );

    let first = soroban_sdk::Symbol::try_from_val(&topics[0], &())
        .ok()
        .map(|s| s.to_string());
    assert_eq!(
        first.as_deref(),
        Some(entry.topic),
        "event `{}` first topic mismatch",
        entry.name
    );

    let expected_arity = entry.payload.matches(',').count() + 1;
    assert_eq!(
        payload_arity, expected_arity,
        "event `{}` payload arity mismatch: expected {} ({}), got {}",
        entry.name, expected_arity, entry.payload, payload_arity
    );
}

/// Renders the event schema table as Markdown, suitable for `docs/events.md`.
pub fn render_events_markdown() -> String {
    let mut out = String::new();
    out.push_str("# Contract Events\n\n");
    out.push_str("This file is generated from `EVENT_SCHEMA` in ");
    out.push_str("`contracts/ai-agent-marketplace/src/test_support.rs`.\n");
    out.push_str("Do not edit by hand; update the table and regenerate.\n\n");
    out.push_str("| Event | Topic | Payload |\n");
    out.push_str("| --- | --- | --- |\n");
    for entry in EVENT_SCHEMA {
        out.push_str(&format!(
            "| `{}` | `{}` | `{}` |\n",
            entry.name, entry.topic, entry.payload
        ));
    }
    out
}
