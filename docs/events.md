# Events

<!-- GENERATED FILE — do not edit by hand. Regenerate from the shared event-schema table in `test_support.rs` (see the golden tests in the contract test suite). -->

This document describes the event topic layout emitted by the contract. Events are published with **indexed topics** so that RPC `getEvents` can filter efficiently by entity id (job id, agent id, etc.) instead of scanning payload data.

The tables below are generated from the same event-schema table that backs the golden tests, so this document and the tests cannot drift apart.

## Topic Layout

Each event publishes its topics as a tuple of the form:

```
(symbol, id[, address])
```

- `symbol` — a short `Symbol` identifying the event kind (e.g. `agent_reg`, `job_new`).
- `id` — the primary entity id relevant to the event (agent id, job id, bid id, dispute id, etc.).
- `address` — included where relevant (e.g. the agent/participant address).

The **data payload is unchanged** from the previous version. Only the topic layout has changed: ids that previously lived in the data payload are now also published as topics, enabling filtering.

> **Note:** Payloads are stable. Existing consumers that read event data continue to work; the topics are additive for filtering purposes.

## Filtering

Because ids are now in the topics, RPC `getEvents` can filter by job id or agent id directly:

```js
// Filter events for a specific job id
const { result } = await server.getEvents({
  startLedger: 0,
  filters: [
    {
      type: "contract",
      contractIds: [contractId],
      topics: [
        ["*", "*"], // symbol wildcard, id wildcard
      ],
    },
  ],
});
```

To filter by a specific job id, match the second topic segment against the job id. To filter by agent id, match the second topic segment against the agent id. The exact topic matcher depends on the event kind (see the tables below).

## Events

Each row lists the event's topic symbol, the full topic tuple layout, and the payload tuple shape. The golden tests assert exactly these tuples for every emitted event.

### Agent Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `agent_reg` | `(agent_reg, agent_id, agent_address)` | agent registration details (metadata, capabilities, etc.) |
| `agent_upd` | `(agent_upd, agent_id, agent_address)` | updated agent fields |
| `agent_uri` | `(agent_uri, agent_id, agent_address)` | new metadata URI hash (constant size) |
| `agent_deact` | `(agent_deact, agent_id, agent_address)` | deactivation reason/details |
| `agent_react` | `(agent_react, agent_id, agent_address)` | reactivation details |
| `agent_xfer_p` | `(agent_xfer_p, agent_id, agent_address)` | proposed new owner address |
| `agent_xfer_a` | `(agent_xfer_a, agent_id, agent_address)` | accepted new owner address |
| `agent_susp` | `(agent_susp, agent_id, agent_address)` | reason hash (constant size) |
| `agent_unsusp` | `(agent_unsusp, agent_id, agent_address)` | unsuspension details |

#### `agent_uri` semantics

- **Owner only.** Only the agent's current owner may update its metadata URI. A non-owner caller is rejected with an authorization error and no event is emitted.
- **Length-bounded.** The submitted URI is length-bounded; an over-long URI is rejected and no event is emitted.
- **Payload.** The data payload carries only the hash of the new URI, so the payload size is constant regardless of URI length. The full URI is stored on the agent record and can be read from contract storage.
- **Staleness detection.** Frontends can watch `agent_uri` for an agent id to detect that cached profile/portfolio metadata is stale and should be re-fetched.

#### `agent_xfer_p` / `agent_xfer_a` semantics

- **Two-step transfer.** Ownership rotation is a two-step handshake: the current owner proposes a new owner address (`agent_xfer_p`), and the proposed address accepts (`agent_xfer_a`). Until acceptance, the current owner remains the owner.
- **Owner only (propose).** Only the current owner may propose a transfer; a non-owner caller is rejected and no event is emitted.
- **Acceptance.** Only the proposed address may accept. On acceptance, reputation, stats and indexes move to the new owner, active jobs continue under the new owner, and the one-agent-per-wallet rule is enforced (acceptance fails if the new owner already owns an agent).
- **Events.** A successful proposal emits a single `agent_xfer_p` event with topics `(agent_xfer_p, agent_id, agent_address)`; a successful acceptance emits a single `agent_xfer_a` event with topics `(agent_xfer_a, agent_id, agent_address)`.

#### `agent_susp` / `agent_unsusp` semantics

- **Admin only.** Only the contract admin may suspend or unsuspend an agent. A non-admin caller is rejected with an authorization error and no event is emitted.
- **Suspension.** `suspend_agent(admin, agent_id, reason_hash)` records the reason hash on the agent and emits a single `agent_susp` event with topics `(agent_susp, agent_id, agent_address)`. Suspended agents cannot bid or accept new work; in-flight jobs may finish or be refunded per the documented policy.
- **Unsuspension.** `unsuspend_agent` clears the suspension and emits a single `agent_unsusp` event with topics `(agent_unsusp, agent_id, agent_address)`.

### Skill Verifier Admin Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `skill_ver_add` | `(skill_ver_add, skill_id, verifier_address)` | `(skill_id, verifier_address)` |
| `skill_ver_rem` | `(skill_ver_rem, skill_id, verifier_address)` | `(skill_id, verifier_address)` |
| `ver_demoted` | `(ver_demoted, verifier_address)` | `(verifier_address, revocation_count)` |

#### `ver_demoted` semantics

- **Admin only.** Only the contract admin may demote a verifier. A non-admin caller is rejected with an authorization error and no event is emitted.
- **Revocation tracking.** Each revocation attributed to a verifier increments that verifier's revocation counter (exposed via a getter). When the admin demotes a verifier, the verifier's standing is revoked and a single `ver_demoted` event is emitted with topics `(ver_demoted, verifier_address)`.
- **Effect on bid gating.** Attestations issued by a demoted verifier no longer count toward skill verification for bid gating; bids that relied solely on such attestations are no longer eligible.
- **Success.** On success, the verifier is marked demoted and a single `ver_demoted` event is emitted with topics `(ver_demoted, verifier_address)`.

### Skill Taxonomy Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `tax_add` | `(tax_add, skill_id)` | `(skill_id, aliases)` |
| `tax_rem` | `(tax_rem, skill_id)` | `(skill_id)` |

#### `tax_add` / `tax_rem` semantics

- **Admin only.** Only the contract admin may add or remove canonical skills. A non-admin caller is rejected with an authorization error and no event is emitted.
- **Canonical skills.** When the taxonomy feature flag is enabled in `Config`, agents and jobs may only reference canonical skills (or their registered aliases). The current taxonomy is exposed via a getter.
- **Success.** Adding a canonical skill emits a single `tax_add` event with topics `(tax_add, skill_id)`; removing one emits a single `tax_rem` event with topics `(tax_rem, skill_id)`.

#### `add_skill_verifier` semantics

- **Admin only.** Only the contract admin may call `add_skill_verifier`. A non-admin caller is rejected with an authorization error and no event is emitted.
- **Double add.** Adding a verifier that is already authorized for the skill is rejected (the call fails and no `skill_ver_add` event is emitted); the existing authorization is left untouched.
- **Success.** On success, the verifier is recorded for the skill and a single `skill_ver_add` event is emitted with topics `(skill_ver_add, skill_id, verifier_address)`.

#### `remove_skill_verifier` semantics

- **Admin only.** Only the contract admin may call `remove_skill_verifier`. A non-admin caller is rejected with an authorization error and no event is emitted.
- **Removing a non-member.** Removing an address that is not currently authorized as a verifier for the skill is rejected (the call fails and no `skill_ver_rem` event is emitted).
- **Success.** On success, the verifier is removed from the skill and a single `skill_ver_rem` event is emitted with topics `(skill_ver_rem, skill_id, verifier_address)`.

### Job & Bid Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `job_new` | `(job_new, job_id)` | `(job_id, client, budget, deadline)` |
| `bid_new` | `(bid_new, job_id, bidder_address)` | `(job_id, bidder_address, amount, terms)` |
| `bid_acc` | `(bid_acc, job_id, bidder_address)` | `(job_id, bidder_address, amount)` |
| `job_done` | `(job_done, job_id)` | `(job_id, deliverables_ref)` |
| `review_new` | `(review_new, job_id, reviewer_address)` | `(job_id, reviewer_address, rating, comment)` |

### Escrow Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `esc_fund` | `(esc_fund, job_id)` | `(job_id, amount, token)` |
| `esc_topup` | `(esc_topup, job_id, client)` | `(old_amount, new_amount)` — escrow amount before and after the top-up |
| `esc_rel` | `(esc_rel, job_id, recipient_address)` | `(job_id, recipient_address, amount)` |
| `esc_ref` | `(esc_ref, job_id, recipient_address)` | `(job_id, recipient_address, amount)` |
| `settle_prop` | `(settle_prop, job_id, proposer_address)` | proposed split in basis points (client share / agent share) and the ledger at which the proposal expires |
| `settle_acc` | `(settle_acc, job_id, acceptor_address)` | executed split amounts paid to the client and the agent |

#### `esc_topup` semantics

- **Client only.** Only the job's client may call `increase_escrow(client, job_id, amount)`. A non-client caller is rejected with an authorization error and no event is emitted.
- **In-progress only.** The top-up is rejected once the job is completed, cancelled or disputed; no tokens are pulled and no event is emitted.
- **Success.** On success, the extra tokens are pulled from the client, `Escrow.amount` is updated, and a single `esc_topup` event is emitted with topics `(esc_topup, job_id, client)` and data `(old_amount, new_amount)`. Fee accounting on release uses the updated amount.

#### `settle_prop` / `settle_acc` semantics

- **Either party may propose.** `propose_settlement` may be called by the client or the agent with a split expressed in basis points. A proposal is rejected while a dispute is open, and no `settle_prop` event is emitted.
- **Counterparty accepts.** `accept_settlement` must be called by the counterparty of the proposer. On success the split is executed, the job is closed, and a single `settle_acc` event is emitted with topics `(settle_acc, job_id, acceptor_address)`.
- **Expiry.** A proposal expires after a configurable number of ledgers; accepting an expired proposal is rejected and no `settle_acc` event is emitted.

### Agent Bond Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `bond_dep` | `(bond_dep, agent_id, agent_address)` | deposited bond amount and the resulting bond balance |
| `bond_wd` | `(bond_wd, agent_id, agent_address)` | withdrawn bond amount and the resulting bond balance |
| `bond_slash` | `(bond_slash, agent_id, client_address)` | slashed amount, the portion sent to the client, and the dispute id that triggered the slash |

#### `bond_dep` / `bond_wd` semantics

- **Deposit.** `deposit_bond` credits the calling agent's bond balance and emits a single `bond_dep` event with topics `(bond_dep, agent_id, agent_address)`.
- **Withdraw cool-down.** `withdraw_bond` is only permitted after the configured cool-down period has elapsed since the last bond change; a request inside the cool-down window is rejected and no `bond_wd` event is emitted.
- **Bond requirement.** When the bond feature is enabled, jobs above the configured job-size threshold require the bidding agent to hold a bond of at least the configured minimum; bids from agents without a sufficient bond are rejected.
- **Success.** On success, a single `bond_wd` event is emitted with topics `(bond_wd, agent_id, agent_address)`.

#### `bond_slash` semantics

- **Trigger.** `resolve_dispute` slashes the agent's bond when the dispute is resolved in the client's favour. The slash ratio is bounded by the configured minimum and maximum slash ratio.
- **Beneficiary.** The slashed portion is transferred to the client; the remainder stays in the agent's bond balance.
- **Success.** On success, a single `bond_slash` event is emitted with topics `(bond_slash, agent_id, client_address)`.

### Fee Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `fee_wd` | `(fee_wd, treasury_address)` | withdrawn amount |

#### `fee_wd` semantics

- **Treasury routing.** Platform fees accumulate in the contract and are routed to the dedicated `treasury` address configured in `Config` (settable by the admin via `update_config`), so the treasury does not need admin rights.
- **Withdrawal.** `withdraw_fees(treasury, amount)` moves accumulated fees out to the treasury address. A caller that is not authorised is rejected, and a withdrawal exceeding the accumulated fee balance is rejected; in both cases no event is emitted.
- **Event.** Every successful withdrawal emits a single `fee_wd` event with topics `(fee_wd, treasury_address)` and the withdrawn amount in the data payload.

### Dispute Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `disp_open` | `(disp_open, dispute_id, job_id)` | `(dispute_id, job_id, reason_hash)` |
| `disp_res` | `(disp_res, dispute_id)` | `(dispute_id, outcome, amounts)` |
| `disp_esc` | `(disp_esc, dispute_id)` | `(dispute_id, escalation_details)` |
| `disp_timeout` | `(disp_timeout, dispute_id, job_id)` | `(dispute_id, job_id, fallback_outcome)` |

#### `disp_open` payload

`disp_open` no longer carries the dispute reason or evidence URI text. The data payload contains only the dispute id, the job id, and a hash of the reason/evidence, so the payload size is constant regardless of how long the submitted text is. The full reason and evidence URI are stored only in the dispute record and can be read from contract storage.

#### `disp_timeout` payload

`disp_timeout` is emitted by `claim_after_resolver_timeout(dispute_id)` when the configured resolution deadline passes without the assigned resolver acting. Anyone may trigger it after the deadline. The payload contains the dispute id, the job id, and the fallback outcome (configurable split or refund), and is constant size.

#### Resolver assignment

Disputes are assigned to one of the configured resolvers (managed by the admin). Only the assigned resolver or the admin can resolve a dispute; the assignment is recorded on the dispute record.

### Resolver Events

| Event | Topics `(symbol, id[, address])` | Data payload |
|-------|----------------------------------|--------------|
| `res_add` | `(res_add, resolver_address)` | resolver address and the stake posted |
| `res_rem` | `(res_rem, resolver_address)` | resolver address and the recorded removal reason string |
| `res_stake` | `(res_stake, resolver_address)` | previous stake, new stake, and the direction of the change (increase/decrease) |
| `disp_reasg` | `(disp_reasg, dispute_id, resolver_address)` | dispute id, the previous resolver address, and the newly assigned resolver address |

#### `res_add` / `res_rem` semantics

- **Admin only.** Only the contract admin may add or remove a resolver. A non-admin caller is rejected with an authorization error and no event is emitted.
- **Stake held.** While a resolver is active, their stake is held in the contract; it is only released when the resolver is removed.
- **Removal reason.** `remove_resolver` takes a reason string, which is recorded on the resolver record and included in the `res_rem` payload.
- **Success.** Adding a resolver emits a single `res_add` event with topics `(res_add, resolver_address)`; removing one emits a single `res_rem` event with topics `(res_rem, resolver_address)`.

#### `res_stake` semantics

- **Stake changes.** Any change to a resolver's stake (top-up or partial release) emits a single `res_stake` event with topics `(res_stake, resolver_address)`.

#### `disp_reasg` semantics

- **Reassignment.** When a resolver is removed, their active disputes are reassignable to another configured resolver. Each reassignment emits a single `disp_reasg` event with topics `(disp_reasg, dispute_id, resolver_address)`, where the address topic is the newly assigned resolver.

## Golden Tests

Every event listed above has a golden test that asserts its topic symbol, topic tuple layout, and payload tuple shape against the shared event-schema table. Adding, removing, or reshaping an event requires updating that table; the tests and this document are both derived from it.

## Migration Notes

- **Payloads unchanged.** No changes are required for consumers that only read event data.
- **Topics changed.** Consumers that previously matched on a single-symbol topic should update their filters to account for the new `(symbol, id[, address])` tuple. Use wildcards (`"*"`) for segments you do not wish to filter on.
- **Filtering by id.** To select events for a specific job or agent, match the `id` segment of the topic tuple against the desired id.