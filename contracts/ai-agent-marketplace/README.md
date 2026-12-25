# AI Agent Marketplace Contract

Reference documentation for the `ai-agent-marketplace` Soroban contract.

- [Entrypoints](#entrypoints)
- [Error codes](#error-codes)
- [Storage layout (`DataKey`)](#storage-layout-datakey)
- [TTL and storage extension](#ttl-and-storage-extension)
- [Events](#events)

---

## Entrypoints

Every entrypoint is invoked through the contract client. The **Signer** column lists who must authorize the call (`require_auth`). Where an entrypoint is admin-gated, the stored `Admin` address must sign.

### Initialization and administration

| Entrypoint | Signer / auth | Errors | Events |
| --- | --- | --- | --- |
| `initialize(admin, token, fee_bps, treasury)` | `admin` (must sign; contract must not already be initialized) | `AlreadyInitialized`, `InvalidFeeBps`, `InvalidToken` | `Initialized` |
| `set_fee(fee_bps)` | stored `Admin` | `NotInitialized`, `Unauthorized`, `InvalidFeeBps` | `FeeUpdated` |
| `set_treasury(treasury)` | stored `Admin` | `NotInitialized`, `Unauthorized` | `TreasuryUpdated` |
| `set_paused(paused)` | stored `Admin` | `NotInitialized`, `Unauthorized` | `PausedChanged` |
| `add_payment_token(token)` | stored `Admin` | `NotInitialized`, `Unauthorized`, `InvalidToken`, `TokenAlreadyAllowed` | `PaymentTokenAdded` |
| `remove_payment_token(token)` | stored `Admin` | `NotInitialized`, `Unauthorized`, `TokenNotAllowed` | `PaymentTokenRemoved` |
| `get_payment_tokens()` | none (read-only) | `NotInitialized` | — |
| `is_payment_token_allowed(token)` | none (read-only) | `NotInitialized` | — |

Notes:

- `initialize` seeds the payment-token allowlist with the configured `token`, so single-asset deployments keep working unchanged.
- `remove_payment_token` only removes the token from the allowlist for **new** jobs. Existing jobs keep their `Job.token` and their escrow remains fully releasable and refundable in that token. Removing a token never strands an existing escrow.

### Jobs

| Entrypoint | Signer / auth | Errors | Events |
| --- | --- | --- | --- |
| `post_job(client, agent, token, budget, milestones, metadata)` | `client` | `NotInitialized`, `ContractPaused`, `InvalidBudget`, `InvalidToken`, `TokenNotAllowed`, `InvalidMilestones`, `MilestoneSumMismatch`, `TooManyMilestones`, `InvalidMilestoneAmount`, `InvalidAgent` | `JobPosted` |
| `cancel_job(job_id)` | `client` (job owner) | `NotInitialized`, `JobNotFound`, `Unauthorized`, `InvalidJobState`, `MilestoneAlreadyReleased` | `JobCancelled` |
| `get_job(job_id)` | none (read-only) | `JobNotFound` | — |
| `list_jobs_by_client(client)` | none (read-only) | — | — |
| `list_jobs_by_agent(agent)` | none (read-only) | — | — |

`post_job` details:

- `token` must be in the payment-token allowlist at the time of posting (`TokenNotAllowed` otherwise). The job stores its own `token`; all escrow, fee and refund movements for that job use `Job.token`, not the contract default.
- `milestones` is optional. When omitted (or empty) the job is a single-milestone job whose sole milestone is the full `budget`.
- When provided, `milestones` is a list of `(amount, description)` entries. The amounts must each be `> 0` (`InvalidMilestoneAmount`), the list must not exceed `MAX_MILESTONES` (`TooManyMilestones`), and the amounts must sum exactly to `budget` (`MilestoneSumMismatch`).

### Deliverables and milestone release

| Entrypoint | Signer / auth | Errors | Events |
| --- | --- | --- | --- |
| `submit_deliverable(job_id, milestone_index, deliverable)` | `agent` (job's assigned agent) | `NotInitialized`, `ContractPaused`, `JobNotFound`, `Unauthorized`, `InvalidJobState`, `InvalidMilestoneIndex`, `MilestoneAlreadySubmitted`, `MilestoneAlreadyReleased`, `EmptyDeliverable` | `DeliverableSubmitted` |
| `approve_deliverable(job_id, milestone_index)` | `client` (job owner) | `NotInitialized`, `ContractPaused`, `JobNotFound`, `Unauthorized`, `InvalidJobState`, `InvalidMilestoneIndex`, `MilestoneNotSubmitted`, `MilestoneAlreadyReleased`, `InsufficientEscrow` | `DeliverableApproved`, `MilestoneReleased`, `FeeCollected` |
| `reject_deliverable(job_id, milestone_index, reason)` | `client` (job owner) | `NotInitialized`, `JobNotFound`, `Unauthorized`, `InvalidJobState`, `InvalidMilestoneIndex`, `MilestoneNotSubmitted`, `MilestoneAlreadyReleased` | `DeliverableRejected` |
| `get_milestones(job_id)` | none (read-only) | `JobNotFound` | — |

Release semantics:

- Each milestone is released independently. `approve_deliverable` transfers that milestone's `amount` minus the proportional fee to the agent, transfers the fee to the treasury, and marks the milestone released.
- The fee is charged proportionally per release: `fee = amount * fee_bps / 10_000`. The fee is computed on the released milestone amount, not on the whole job budget.
- When the final milestone is released the job transitions to `Completed` and emits `JobCompleted`.
- `submit_deliverable` and `approve_deliverable` accept `milestone_index`; for single-milestone jobs the index is `0`.

### Disputes

| Entrypoint | Signer / auth | Errors | Events |
| --- | --- | --- | --- |
| `raise_dispute(job_id, milestone_index, reason)` | `client` or `agent` (job participant) | `NotInitialized`, `JobNotFound`, `Unauthorized`, `InvalidJobState`, `InvalidMilestoneIndex`, `MilestoneAlreadyReleased`, `DisputeAlreadyOpen`, `EmptyReason` | `DisputeRaised` |
| `resolve_dispute(job_id, milestone_index, client_share_bps)` | stored `Admin` (arbiter) | `NotInitialized`, `Unauthorized`, `JobNotFound`, `InvalidJobState`, `InvalidMilestoneIndex`, `DisputeNotOpen`, `InvalidShareBps`, `InsufficientEscrow` | `DisputeResolved`, `MilestoneReleased`, `FeeCollected` |
| `get_dispute(job_id, milestone_index)` | none (read-only) | `JobNotFound`, `InvalidMilestoneIndex` | — |

Dispute semantics:

- A dispute targets a single milestone (`milestone_index`). Other milestones on the same job remain releasable unless the job is otherwise locked.
- `resolve_dispute` splits the disputed milestone's escrow between client and agent according to `client_share_bps` (0–10 000). The fee is charged proportionally on the amount paid to the agent.
- A milestone that has already been released cannot be disputed (`MilestoneAlreadyReleased`).

### Refunds

| Entrypoint | Signer / auth | Errors | Events |
| --- | --- | --- | --- |
| `refund_job(job_id)` | stored `Admin` | `NotInitialized`, `Unauthorized`, `JobNotFound`, `InvalidJobState`, `NothingToRefund` | `JobRefunded` |
| `claim_refund(job_id)` | `client` (job owner) | `NotInitialized`, `JobNotFound`, `Unauthorized`, `InvalidJobState`, `NothingToRefund` | `RefundClaimed` |

Refund semantics:

- Refunds are paid in `Job.token` — the token the job was posted with — even if that token has since been removed from the allowlist.
- Only unreleased milestone amounts are refundable. Already-released milestones are not clawed back.

---

## Error codes

All errors are returned as `ContractError` variants. The numeric discriminant is stable and part of the contract ABI.

| # | Error | Returned when |
| --- | --- | --- |
| 1 | `AlreadyInitialized` | `initialize` is called on a contract that already has an `Admin` stored. |
| 2 | `NotInitialized` | Any entrypoint that requires configuration is called before `initialize`. |
| 3 | `Unauthorized` | The required signer did not authorize the call, or the caller is not the stored `Admin` / job owner / assigned agent for the operation. |
| 4 | `ContractPaused` | A state-changing job entrypoint (`post_job`, `submit_deliverable`, `approve_deliverable`) is called while the contract is paused. |
| 5 | `InvalidFeeBps` | `fee_bps` passed to `initialize` or `set_fee` is greater than `MAX_FEE_BPS` (10 000). |
| 6 | `InvalidToken` | A token address is the contract's own address, the zero/invalid address, or otherwise not a valid token contract. |
| 7 | `TokenNotAllowed` | `post_job` references a token that is not in the payment-token allowlist. |
| 8 | `TokenAlreadyAllowed` | `add_payment_token` is called for a token already present in the allowlist. |
| 9 | `TokenNotAllowed` (removal) | `remove_payment_token` is called for a token that is not in the allowlist. |
| 10 | `InvalidBudget` | `post_job` is called with a budget of zero or below the minimum. |
| 11 | `InvalidAgent` | `post_job` is called with an agent address equal to the client or an invalid address. |
| 12 | `InvalidMilestones` | The supplied milestone list is malformed (e.g. empty entries or missing descriptions). |
| 13 | `MilestoneSumMismatch` | The milestone amounts do not sum exactly to the job `budget`. |
| 14 | `TooManyMilestones` | The milestone list exceeds `MAX_MILESTONES`. |
| 15 | `InvalidMilestoneAmount` | A milestone amount is zero or negative. |
| 16 | `InvalidMilestoneIndex` | `milestone_index` is out of range for the job's milestone list. |
| 17 | `MilestoneAlreadySubmitted` | `submit_deliverable` is called for a milestone that already has a pending deliverable. |
| 18 | `MilestoneNotSubmitted` | `approve_deliverable` or `reject_deliverable` is called for a milestone with no submitted deliverable. |
| 19 | `MilestoneAlreadyReleased` | An operation targets a milestone whose funds have already been released (approve, reject, dispute, or cancel). |
| 20 | `MilestoneAlreadyReleased` (cancel) | `cancel_job` is called after at least one milestone has been released. |
| 21 | `EmptyDeliverable` | `submit_deliverable` is called with an empty deliverable payload. |
| 22 | `EmptyReason` | `raise_dispute` is called with an empty reason string. |
| 23 | `JobNotFound` | A job id does not exist in storage. |
| 24 | `InvalidJobState` | The job is not in a state that permits the requested transition (e.g. approving a cancelled job, disputing a completed job). |
| 25 | `DisputeAlreadyOpen` | `raise_dispute` is called for a milestone that already has an open dispute. |
| 26 | `DisputeNotOpen` | `resolve_dispute` is called for a milestone with no open dispute. |
| 27 | `InvalidShareBps` | `client_share_bps` passed to `resolve_dispute` is greater than 10 000. |
| 28 | `InsufficientEscrow` | The contract's escrow balance for the job's token is less than the amount required to release or refund. |
| 29 | `NothingToRefund` | `refund_job` or `claim_refund` is called when no unreleased milestone funds remain. |
| 30 | `InvalidJobState` (refund) | A refund is requested for a job that is already completed or fully refunded. |
| 31 | `InvalidJobState` (submit) | `submit_deliverable` is called on a job that is not `InProgress`. |
| 32 | `InvalidJobState` (approve) | `approve_deliverable` is called on a job that is not `InProgress`. |
| 33 | `InvalidJobState` (dispute) | `raise_dispute` is called on a job that is `Completed` or `Cancelled`. |
| 34 | `InvalidJobState` (resolve) | `resolve_dispute` is called on a job that is not `Disputed`. |
| 35 | `InvalidJobState` (cancel) | `cancel_job` is called on a job that is already `Completed`, `Cancelled`, or `Disputed`. |
| 36 | `InvalidJobState` (claim) | `claim_refund` is called on a job that is not in a refundable state. |
| 37 | `InvalidJobState` (reject) | `reject_deliverable` is called on a job that is not `InProgress`. |
| 38 | `InvalidJobState` (milestone) | A milestone operation is attempted on a job whose milestone list is not initialized. |
| 39 | `Unauthorized` (agent) | `submit_deliverable` is called by an address other than the job's assigned agent. |
| 40 | `Unauthorized` (client) | `approve_deliverable`, `reject_deliverable`, `cancel_job`, or `claim_refund` is called by an address other than the job's client. |
| 41 | `Unauthorized` (dispute) | `raise_dispute` is called by an address that is neither the job's client nor its agent. |
| 42 | `Unauthorized` (arbiter) | `resolve_dispute` or `refund_job` is called by an address other than the stored `Admin`. |
| 43 | `Unauthorized` (admin) | An admin-only entrypoint (`set_fee`, `set_treasury`, `set_paused`, `add_payment_token`, `remove_payment_token`) is called by a non-admin. |
| 44 | `InvalidToken` (allowlist) | `add_payment_token` is called with a token address that fails token validation. |
| 45 | `InvalidToken` (job) | `post_job` is called with a token address that fails token validation. |
| 46 | `InvalidFeeBps` (overflow) | The fee computation overflows or produces a fee greater than the released amount. |
| 47 | `InvalidBudget` (overflow) | The budget or milestone sum overflows `i128`. |
| 48 | `InvalidMilestones` (duplicate) | The milestone list contains duplicate indices or malformed ordering. |
| 49 | `InvalidAgent` (self) | `post_job` is called with the client as the agent. |
| 50 | `InvalidToken` (treasury) | `set_treasury` is called with an invalid treasury address. |
| 51 | `InvalidJobState` (paused) | A job transition is attempted while the contract is paused and the transition is not permitted in the paused state. |

> Note: several variants are reused across entrypoints with distinct triggering conditions; the table lists each condition separately so integrators can map a returned discriminant plus call site to the exact cause.

---

## Storage layout (`DataKey`)

All persistent state is keyed by `DataKey`. Instance storage holds configuration; persistent storage holds jobs, milestones and disputes.

### Instance storage

| `DataKey` | Value type | Description |
| --- | --- | --- |
| `Admin` | `Address` | Contract administrator / arbiter. |
| `Token` | `Address` | Default payment token (seeded into the allowlist at `initialize`). |
| `FeeBps` | `u32` | Fee in basis points (0–10 000). |
| `Treasury` | `Address` | Fee recipient. |
| `Paused` | `bool` | Global pause flag. |
| `JobCount` | `u64` | Monotonic job id counter. |
| `PaymentTokens` | `Vec<Address>` | Payment-token allowlist. |
| `PaymentTokenIndex` | `Map<Address, u32>` | Index of each allowed token in `PaymentTokens` for O(1) membership checks. |

### Persistent storage

| `DataKey` | Value type | Description |
| --- | --- | --- |
| `Job(u64)` | `Job` | Job record: `client`, `agent`, `token`, `budget`, `status`, `milestone_count`, `released_amount`, `metadata`. |
| `Milestone(u64, u32)` | `Milestone` | Milestone record: `amount`, `description`, `status`, `deliverable`, `reject_reason`. |
| `Milestones(u64)` | `Vec<Milestone>` | Ordered milestone list for a job. |
| `Dispute(u64, u32)` | `Dispute` | Dispute record for a job milestone: `opened_by`, `reason`, `status`, `client_share_bps`. |
| `ClientJobs(Address)` | `Vec<u64>` | Job ids posted by a client. |
| `AgentJobs(Address)` | `Vec<u64>` | Job ids assigned to an agent. |
| `Escrow(u64)` | `i128` | Escrowed amount remaining for a job, denominated in `Job.token`. |

`Job.token` is immutable after `post_job`. All escrow, fee and refund transfers read `Job.token`; the contract default `Token` is only used to seed the allowlist and as a fallback for legacy single-token jobs.

---

## TTL and storage extension

Soroban entries expire unless their TTL is extended. The contract extends TTLs on write and on read of hot entries:

- **Instance storage** (`Admin`, `Token`, `FeeBps`, `Treasury`, `Paused`, `JobCount`, `PaymentTokens`, `PaymentTokenIndex`): TTL is extended on every state-changing entrypoint to `INSTANCE_TTL_LEDGERS`.
- **Job and milestone entries** (`Job(id)`, `Milestones(id)`, `Milestone(id, i)`): TTL is extended on `post_job`, `submit_deliverable`, `approve_deliverable`, `reject_deliverable`, `raise_dispute`, `resolve_dispute`, `cancel_job`, `refund_job`, and `claim_refund` to `PERSISTENT_TTL_LEDGERS`.
- **Dispute entries** (`Dispute(id, i)`): TTL is extended on `raise_dispute` and `resolve_dispute`.
- **Index entries** (`ClientJobs`, `AgentJobs`): TTL is extended whenever a job is posted or its status changes.
- **Escrow entries** (`Escrow(id)`): TTL is extended on every escrow mutation (post, release, refund).

Read-only getters (`get_job`, `get_milestones`, `get_dispute`, `list_jobs_by_client`, `list_jobs_by_agent`, `get_payment_tokens`, `is_payment_token_allowed`) do not extend TTLs; callers that need to keep an entry alive should perform a state-changing call or rely on the write-path extensions.

---

## Events

Event topics and payloads are documented in [`docs/events.md`](../../../docs/events.md). The contract emits:

- Lifecycle: `Initialized`, `FeeUpdated`, `TreasuryUpdated`, `PausedChanged`
- Allowlist: `PaymentTokenAdded`, `PaymentTokenRemoved`
- Jobs: `JobPosted`, `JobCancelled`, `JobCompleted`, `JobRefunded`, `RefundClaimed`
- Milestones: `DeliverableSubmitted`, `DeliverableApproved`, `DeliverableRejected`, `MilestoneReleased`, `FeeCollected`
- Disputes: `DisputeRaised`, `DisputeResolved`

See [`docs/events.md`](../../../docs/events.md) for the exact topic tuples and payload shapes.