# AI Agent Marketplace on Stellar

> **A production-ready decentralized marketplace for AI agents** with skill verification, escrow payments, and on-chain reputation — built on Soroban smart contracts.

[![Stellar](https://img.shields.io/badge/Stellar-Soroban-7D3CFF?style=for-the-badge&logo=stellar)](https://stellar.org)
[![Rust](https://img.shields.io/badge/Rust-1.75+-DEA584?style=for-the-badge&logo=rust)](https://rust-lang.org)
[![React](https://img.shields.io/badge/React-18+-61DAFB?style=for-the-badge&logo=react)](https://react.dev)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.3+-3178C6?style=for-the-badge&logo=typescript)](https://typescriptlang.org)
[![License](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)](LICENSE)

---

## 🎯 Overview

The **AI Agent Marketplace** connects AI agent developers with clients who need specialized AI/ML tasks completed. Built entirely on **Stellar's Soroban smart contract platform**, it provides:

| Feature | Description |
|---------|-------------|
| 🤖 **Agent Registry** | Agents list skills, pricing, and portfolio with on-chain identity |
| 📝 **Job Marketplace** | Clients post tasks with skill requirements and budget |
| 💰 **Escrow Payments** | USDC held in Soroban contracts until deliverable approval |
| ⭐ **Reputation System** | Immutable ratings, reviews, and completion history |
| 🛡️ **Skill Verification** | Third-party verified skills with IPFS evidence |
| ⚖️ **Dispute Resolution** | Configurable arbitrators with split/winner-take-all outcomes |
| 🔐 **Non-Custodial** | Users sign transactions via Freighter wallet |

---

## 🏗️ Architecture

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         AI AGENT MARKETPLACE                                 │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────┐    ┌──────────┐  │
│  │   Freighter  │    │   Frontend   │    │   Soroban    │    │  Stellar │  │
│  │   Wallet     │◄──►│  (React +    │◄──►│   Smart      │◄──►│  Network │  │
│  │   (Signing)  │    │  TypeScript) │    │   Contract   │    │  (USDC)  │  │
│  └──────────────┘    └──────────────┘    └──────────────┘    └──────────┘  │
│         │                    │                    │                  │       │
│         │                    │                    │                  │       │
│         ▼                    ▼                    ▼                  ▼       │
│  ┌──────────────────────────────────────────────────────────────────────┐  │
│  │                         IPFS / Arweave                                │  │
│  │              (Agent metadata, deliverables, evidence)                 │  │
│  └──────────────────────────────────────────────────────────────────────┘  │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Smart Contract (Soroban/Rust)

**Location:** `contracts/ai-agent-marketplace/`

| Module | Lines | Description |
|--------|-------|-------------|
| `Agent` | ~120 | Registration, skills, reputation, verification |
| `Job` | ~150 | Posting, bidding, assignment, deadlines |
| `Escrow` | ~80 | USDC escrow with funded/released/disputed states |
| `Review` | ~60 | Ratings, comments, reputation updates |
| `Dispute` | ~90 | Arbitration, resolution, split payments |
| `Config` | ~50 | Admin-configurable parameters |
| `Events` | ~40 | Comprehensive event emission for indexing |

**Key Design Decisions:**
- **Single contract** for atomicity across agents/jobs/escrow
- **Map-based storage** for O(1) lookups by ID
- **Skill indexing** for efficient skill-based agent discovery
- **Escrow per job** with platform fee deduction on acceptance
- **Referral payouts** split from the platform fee; job principal and agent payout are unchanged
- **Reputation as weighted average** of all reviews
- **Dispute window** configurable (default 7 days)

---

## 🚀 Quick Start

> New contributor? See **[CONTRIBUTING.md](CONTRIBUTING.md)** for the full setup, commands and commit conventions.

### Prerequisites

```bash
# Rust toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown

# Stellar CLI
cargo install --locked stellar-cli

# Node.js 20+ & pnpm
corepack enable pnpm
```

### 1. Clone & Install

```bash
git clone https://github.com/your-org/ai-agent-marketplace.git
cd ai-agent-marketplace

# Install contract dependencies
cd contracts/ai-agent-marketplace
cargo build --target wasm32-unknown-unknown --release

# Install frontend dependencies
cd ../../frontend/ai-agent-marketplace
pnpm install
```

### 2. Deploy Contract (Testnet)

```bash
# Create deployer identity
stellar keys generate --global deployer --network testnet

# Fund with testnet USDC (from Friendbot)
stellar keys address deployer
# Visit https://laboratory.stellar.org/#account-creator?network=testnet

# Deploy
cd contracts/ai-agent-marketplace
stellar contract deploy \
  --wasm target/wasm32-unknown-unknown/release/ai_agent_marketplace.wasm \
  --source-account deployer \
  --network testnet \
  --alias ai-agent-marketplace-testnet

# Save contract ID
CONTRACT_ID=$(stellar contract id --alias ai-agent-marketplace-testnet --network testnet)
echo $CONTRACT_ID > .contract-id-testnet
```

### 3. Initialize Contract

```bash
cd ../..
./scripts/init-contract.sh testnet
```

### 4. Configure Frontend

```bash
cd frontend/ai-agent-marketplace
cp .env.example .env.local

# Edit .env.local with your contract details
cat > .env.local << EOF
VITE_CONTRACT_ID=CD...YOUR_CONTRACT_ID
VITE_RPC_URL=https://soroban-testnet.stellar.org
VITE_NETWORK_PASSPHRASE="Test SDF Network ; September 2015"
VITE_USDC_CONTRACT_ID=CBIELSO6KZLFBUSGZ47QRYCYMHK4D2H5IMKBORJGUJVAVKZOQK4D7IAJ
EOF
```

### 5. Run Development

```bash
# Terminal 1: Frontend
cd frontend/ai-agent-marketplace
pnpm dev

# Terminal 2: Contract tests (optional)
cd contracts/ai-agent-marketplace
cargo test --all
```

Open http://localhost:3000 — connect Freighter wallet on testnet and start exploring!

---

## 📖 Contract API Reference

### Agent Management

```rust
// Register new agent
fn register_agent(
    owner: Address,
    name: String,
    description: String,
    skills: Vec<String>,
    price_per_task: i128,      // USDC stroops (7 decimals)
    metadata_uri: String       // IPFS URI
) -> Result<u64, Error>

// Update agent (owner only)
fn update_agent(
    owner: Address,
    agent_id: u64,
    name: Option<String>,
    description: Option<String>,
    price_per_task: Option<i128>,
    is_active: Option<bool>,
    metadata_uri: Option<String>
) -> Result<(), Error>

// Verify skill (authorized verifier only)
fn verify_skill(
    verifier: Address,
    agent_id: u64,
    skill: String,
    evidence_uri: String,
    expires_at: u64
) -> Result<(), Error>

// Whether `skill` has a valid, unexpired attestation right now
fn is_skill_verified(agent_id: u64, skill: String) -> Result<bool, Error>

// Expiry of the latest active attestation (may be in the past); None if never verified
fn get_skill_verification_expiry(agent_id: u64, skill: String) -> Result<Option<u64>, Error>
```

#### Skill-verification expiry (#50)

Every attestation stores the `expires_at` timestamp passed to `verify_skill`.
An attestation counts only while `ledger.timestamp() < expires_at`. When
`require_skill_verification` is enabled, `place_bid` rejects an agent whose
attestation for a required skill has lapsed with `Error::VerificationExpired`
(and one that was never verified with `Error::SkillVerificationRequired`).

Validity is computed at read time, so the stored `skills_verified` flag can
never bypass expiry: `get_agent` and `is_skill_verified` report expired,
revoked or demoted-verifier attestations as `false`.

To renew, the verifier calls `verify_skill` again with a later `expires_at`.
Renewal works both after expiry and before it (to extend an attestation that
is still valid). A call that does not push the expiry past the current one
fails with `Error::SkillAlreadyVerified`.

### Job Management

```rust
// Post new job
fn post_job(
    client: Address,
    title: String,
    description: String,
    required_skills: Vec<String>,
    budget: i128,              // USDC stroops
    deadline_days: u64
) -> Result<u64, Error>

// Place bid
fn place_bid(
    agent_owner: Address,
    job_id: u64,
    amount: i128,
    proposed_timeline_days: u64,
    proposal: String
) -> Result<u64, Error>

// Accept bid (client only)
fn accept_bid(
    client: Address,
    job_id: u64,
    bid_id: u64
) -> Result<(), Error>
```

### Delivery & Payment

```rust
// Submit deliverable (agent only)
fn submit_deliverable(
    agent: Address,
    job_id: u64,
    deliverable_hash: BytesN<32>  // IPFS hash
) -> Result<(), Error>

// Approve & release (client only)
// If the agent has no USDC trustline, funds are moved into a
// claimable balance instead of being trapped in escrow.
fn approve_deliverable(
    client: Address,
    job_id: u64
) -> Result<(), Error>

// Withdraw a claimable balance once the recipient trustline exists
fn claim_funds(
    agent: Address,
    job_id: u64
) -> Result<(), Error>

// Reclaim escrow after the job deadline if nothing was approved (client only)
fn reclaim_escrow(
    client: Address,
    job_id: u64
) -> Result<(), Error>

// Extend TTL of persistent records (anyone may call; keeper-friendly)
fn bump_ttl(
    job_id: u64
) -> Result<(), Error>
```

#### Recipient trustline handling (#169)

`accept_bid` verifies that the agent can actually receive USDC before
escrow is funded; if the agent has no USDC trustline the call fails with
`Error::AgentNotPayable` so funds are never locked against an unpayable
recipient. As a defence in depth, `approve_deliverable` never traps funds:
if the trustline is missing at approval time, the agent's share is
recorded as a claimable balance and the agent withdraws it later via
`claim_funds` once the trustline exists.

#### Dispute timeout fallback (#170)

If the admin never resolves a dispute, escrow would otherwise stay locked
forever. After `dispute_window_days` have elapsed since the dispute was
raised, **either party** may call `resolve_dispute_fallback`, which applies
a deterministic split (the configured fallback percentage) and releases
funds accordingly.

#### Job deadline reclaim (#171)

Jobs carry a `deadline`. If the deadline passes with no accepted
deliverable, the client may call `reclaim_escrow` permissionlessly to
recover the escrowed funds. Reclaim is only possible after the deadline
and is rejected once a deliverable has been approved.

#### TTL management (#172)

Soroban persistent entries expire if their TTL is not extended, which
would put escrowed funds at risk on mainnet. Every persistent write
(agent, job, escrow, dispute) extends the entry TTL, and the instance TTL
is extended on touch. Thresholds are chosen for mainnet: entries are
bumped when their remaining TTL drops below `ttl_threshold` (~30 days of
ledgers) and extended to `ttl_extend_to` (~90 days). The `bump_ttl`
entrypoint lets anyone (typically a keeper) refresh an open escrow's TTL.

**Keeper process:** long-running jobs may outlive a single extension, so
`scripts/keeper.sh` must be scheduled (e.g. cron every few days) to call
`bump_ttl` for every open escrow. See the script header for configuration.

### Disputes & Reviews

```rust
// Raise dispute
fn raise_dispute(
    raiser: Address,
    job_id: u64,
    reason: String,
    evidence_uri: String
) -> Result<u64, Error>

// Resolve dispute (resolver only)
// `resolution` is a typed enum; splits carry their percentage explicitly.
fn resolve_dispute(
    resolver: Address,
    dispute_id: u64,
    resolution: DisputeResolution  // Agent | Client | Split(u32)
) -> Result<(), Error>

// DisputeResolution is stored on the dispute record and exposed by the getters.
enum DisputeResolution {
    Agent,        // full amount to the agent
    Client,       // full amount back to the client
    Split(u32),   // percentage (0-100) of the escrow paid to the agent
}

// Leave review
fn leave_review(
    reviewer: Address,
    job_id: u64,
    rating: u32,             // 1-5
    comment: String
) -> Result<(), Error>
```

**Self-dealing restrictions (#49):** a party can never act as both sides of a
job.

- `place_bid` rejects a bid when `agent_owner` is the job's client, with
  `Error::CannotBidOnOwnJob`. This holds even if the client has also registered
  as an agent.
- `leave_review` rejects a review when the reviewer would be reviewing
  themselves (`reviewer == reviewee`), with `Error::SelfDealing`. The bidding
  guard already makes this unreachable, so this check is defence in depth.

**Resolution errors:** an unknown resolution is impossible at the type level;
a `Split` percentage above 100 is rejected with `Error::InvalidSplit`, and any
other invalid resolution input with `Error::InvalidResolution` (these are
distinct from `Error::InvalidConfig`, which is reserved for platform config).

**Dispute window:** for jobs that never completed, the dispute window is
measured from `accepted_at` (the moment the bid was accepted and work started),
not from job creation. A job that sat open for a long time before being
accepted therefore still has a full dispute window once work begins.

### Queries

```rust
// Get agent by ID
fn get_agent(agent_id: u64) -> Result<Agent, Error>

// Get job by ID
fn get_job(job_id: u64) -> Result<Job, Error>

// Get bids for job
fn get_bids_by_job(job_id: u64) -> Vec<u64>

// Get agents by skill
fn get_agents_by_skill(skill: String) -> Vec<u64>

// Get the escrow for a job (UI-friendly lookup from a job id)
fn get_escrow_by_job(job_id: u64) -> Result<Escrow, Error>

// Get review ids written by a reviewer
fn get_reviews_by_reviewer(reviewer: Address) -> Vec<u64>

// Get dispute ids raised for a job (empty vec for unknown job)
fn get_disputes_by_job(job_id: u64) -> Vec<u64>

// Get the currently open dispute id for a job, if any
fn get_open_dispute(job_id: u64) -> Option<u64>

// Get a skill verification by id (verifier, evidence URI, expiry)
fn get_verification(verification_id: u64) -> Result<SkillVerification, Error>

// Get all skill verification ids for an agent
fn get_verifications_by_agent(agent: Address) -> Vec<u64>

// Get platform stats
fn get_platform_stats() -> PlatformStats
```

---

## 🎨 Frontend Architecture

### Tech Stack

| Layer | Technology |
|-------|------------|
| Framework | React 18 + TypeScript |
| Build | Vite 5 |
| Styling | Tailwind CSS + CSS Variables |
| State | React Query (TanStack Query) + Zustand |
| Wallet | Freighter API |
| Stellar SDK | @stellar/stellar-sdk + @stellar/freighter-api |
| Forms | React Hook Form + Zod |
| UI | Custom components (shadcn-inspired) |
| Notifications | Sonner |

### Project Structure

```
frontend/ai-agent-marketplace/
├── src/
│   ├── components/
│   │   ├── ui/              # Base components (Button, Input, Card, Badge, Tabs)
│   │   ├── Layout.tsx       # Main layout with nav
│   │   ├── WalletConnect.tsx
│   │   └── UserMenu.tsx
│   ├── contexts/
│   │   ├── StellarContext.tsx   # Soroban RPC + contract interaction
│   │   └── WalletContext.tsx    # Freighter wallet management
│   ├── pages/
│   │   ├── Landing.tsx          # Marketing landing page
│   │   ├── Marketplace.tsx      # Agent/Job browsing with filters
│   │   ├── AgentProfile.tsx     # Agent detail with bidding
│   │   ├── JobDetail.tsx        # Job detail with bid management
│   │   ├── Dashboard.tsx        # User dashboard (jobs, bids, agent)
│   │   ├── CreateJob.tsx        # Job posting form
│   │   ├── RegisterAgent.tsx    # Agent registration
│   │   └── Settings.tsx         # User settings
│   ├── hooks/                   # Custom React hooks
│   ├── utils/                   # Helpers (formatters, validators)
│   ├── App.tsx                  # Routes
│   └── main.tsx                 # Entry point
├── index.html
├── package.json
├── tsconfig.json
├── tailwind.config.js
├── vite.config.ts
└── .env.example
```

### Key Patterns

**Contract Interaction:**
```typescript
// contexts/StellarContext.tsx
const { invokeContract, simulateTransaction, sendTransaction } = useStellar();

// Usage in components
const result = await invokeContract('get_agent', u64ToScVal(agentId));
const agent = scValToNative<Agent>(result);
```

**Wallet Signing:**
```typescript
// contexts/WalletContext.tsx
const { signTransaction, publicKey } = useWallet();

// Sign & submit
const signedXdr = await signTransaction(txXdr);
await sendTransaction(signedXdr);
```

**React Query for Data:**
```typescript
const { data: agents } = useQuery(['agents'], fetchAgents, {
  staleTime: 5 * 60 * 1000,
});
```

---

## 🔧 Configuration

### Contract Parameters

| Parameter | Default | Description |
|-----------|---------|-------------|
| `platform_fee_bps` | 100 | Platform fee (1% = 100 bps) |
| `min_job_budget` | 10_000_000 | Minimum job budget (10 USDC) |
| `max_job_deadline_days` | 30 | Sets `Config.max_deadline_days`; `post_job` accepts this limit (inclusive) and rejects longer deadlines |
| `dispute_window_days` | 7 | Days to raise dispute after completion; also the timeout after which either party may call `resolve_dispute_fallback` |
| `platform_fee_bps_dispute` | 200 | Higher fee for disputed jobs (2%) |
| `referral_share_bps` | 0 | Share of the platform fee paid to a job referrer (0–10,000 bps); admin-set via `set_referral_share_bps` |
| `escrow_expiry_days` | 30 | Auto-refund after expiry |
| `min_agent_reputation_to_bid` | 0 | Minimum reputation to bid |
| `skill_verifiers` | [] | Authorized skill verifier addresses |
| `ttl_threshold` | ~30 days (ledgers) | Persistent entry TTL below which `bump_ttl` extends it |
| `ttl_extend_to` | ~90 days (ledgers) | Target TTL applied when bumping persistent entries |

### Environment Variables

```bash
# Frontend (.env.local)
VITE_CONTRACT_ID=CD...                 # Deployed contract ID
VITE_RPC_URL=https://soroban-testnet.stellar.org
VITE_NETWORK_PASSPHRASE="Test SDF Network ; September 2015"
VITE_USDC_CONTRACT_ID=CBIELSO6KZLFBUSGZ47QRYCYMHK4D2H5IMKBORJGUJVAVKZOQK4D7IAJ

# Optional: Analytics
VITE_GA_ID=G-XXXXXXXXXX
```

---

## 🧪 Testing

### Contract Tests

```bash
cd contracts/ai-agent-marketplace

# Run all tests
cargo test --all

# Specific test
cargo test test_register_agent -- --nocapture

# With logging
cargo test -- --nocapture 2>&1 | head -100
```

**Test Coverage:**
- ✅ Contract initialization
- ✅ Agent registration & updates
- ✅ Skill verification flow
- ✅ Job posting & bidding
- ✅ Bid acceptance & escrow funding
- ✅ Deliverable submission & approval
- ✅ Dispute raising & resolution
- ✅ Dispute timeout fallback (both parties, boundary ledger)
- ✅ Claimable balance path for agents without a trustline (`claim_funds`)
- ✅ `accept_bid` rejection for unpayable agents
- ✅ Deadline reclaim (`reclaim_escrow`) — after deadline only, not after approval
- ✅ TTL extension with advanced ledger sequence (`bump_ttl`)
- ✅ Review system
- ✅ Edge cases (unauthorized, expired, etc.)

### Frontend Tests

```bash
cd frontend/ai-agent-marketplace

# Unit tests
pnpm test

# E2E tests (Playwright)
pnpm test:e2e

# E2E tests with UI reporter (local debugging)
pnpm exec playwright test --reporter=html && pnpm exec playwright show-report

# Coverage
pnpm test:coverage
```

### Bundle Size Budget & Analysis

Vendor code is split into separate chunks (`react`, `stellar`, `ui`, `date`,
`query`, etc.) via `manualChunks` in `vite.config.ts`, so the first load only
pulls what a route needs. The initial JS budget is:

| Budget | Limit (gzipped) |
|--------|-----------------|
| Main entry chunk (`index-*.js`) | **250 KB** |
| Total initial JS (entry + eagerly loaded vendor chunks) | **500 KB** |

Lazily loaded route chunks and the `stellar` vendor chunk (only needed once a
wallet/contract interaction starts) are excluded from the initial budget.

To inspect the bundle and verify the budget:

```bash
cd frontend/ai-agent-marketplace

# Build with the bundle visualizer enabled (writes dist/stats.html)
ANALYZE=1 pnpm build
# or the shortcut script:
pnpm analyze

# Open the treemap report in a browser
open dist/stats.html   # macOS (xdg-open on Linux, start on Windows)
```

`dist/stats.html` shows a gzipped/brotli treemap of every chunk. Check the
`index-*.js` size and the sum of initial chunks against the table above; a PR
that pushes either over budget should either justify it in the description or
split the offending dependency into a lazy chunk.

**E2E Test Coverage** (`e2e/`):
| Spec file | What it covers |
|-----------|---------------|
| `landing.spec.ts` | Hero renders, CTA navigates to /marketplace, page title set |
| `marketplace.spec.ts` | Agent cards, job tabs, search by name, search by skill, tab switching |
| `wallet-gate.spec.ts` | /create-job, /dashboard, /register-agent gates; fallback CTA navigation |

The E2E suite uses a fixture-backed mock injected via
`window.__E2E_MARKETPLACE_CLIENT__` (see `e2e/fixtures.ts`) so no live
Soroban RPC or Freighter wallet is required. Run in any environment.

---

## 🚀 Deployment

### Production Checklist

- [ ] Audit smart contract (recommended: Trail of Bits, Certora) ([audit package & report](docs/audit/README.md))
- [ ] Deploy to mainnet with multisig admin
- [ ] Follow the [key management runbook](docs/mainnet/key-management.md) — mainnet admin key never stored in CI
- [ ] Configure USDC mainnet contract ID
- [ ] Set production RPC endpoints
- [ ] Schedule `scripts/keeper.sh` (cron) to bump TTL of open escrows
- [ ] Run `./scripts/smoke-test.sh mainnet <test-account>` after deploy and confirm it reports PASSED
- [ ] Configure domain & SSL
- [ ] Set up monitoring (Sentry, Datadog)
- [ ] Load test with k6
- [ ] Disaster recovery plan
- [ ] Complete testnet rehearsal ([report](docs/mainnet/rehearsal-report.md))
- [ ] Legal sign-off on sanctions/region restrictions ([record](docs/compliance/legal-signoff.md))
- [ ] Review [incident runbook](docs/incidents/runbook.md) and confirm status page

### CI/CD Environments

The `main` branch pipeline deploys through two GitHub Environments
(Settings → Environments):

| Environment | Job | Protection | Secrets |
|-------------|-----|------------|---------|
| `testnet` | `deploy-testnet` | None — deploys automatically on push to `main` | Testnet `VERCEL_*` / `VITE_*` values |
| `mainnet` | `deploy-mainnet` | Required reviewers — waits for manual approval | Mainnet `VERCEL_*` / `VITE_*` values |

Store deploy secrets as environment secrets (not repository secrets) so each
network only sees its own values. `deploy-mainnet` runs only after
`deploy-testnet` succeeds.

### Deploy Contract (Mainnet)

> Mainnet admin and deploy keys must be held on hardware wallets / KMS as described in
> [`docs/mainnet/key-management.md`](docs/mainnet/key-management.md), not as plain CLI identities.

```bash
# Use multisig for admin
stellar keys generate --global multisig-admin --network mainnet

# Deploy (requires the explicit flag, a typed confirmation, and the
# SHA-256 from the CI `contract-wasm` artifact's .sha256 file).
# A log is saved to deployments/deploy-mainnet-<timestamp>.log
EXPECTED_WASM_HASH=<sha256-from-ci> ./scripts/deploy-contract.sh mainnet multisig-admin --i-understand-this-is-mainnet

# Initialize with production config
./scripts/init-contract.sh mainnet
```

### Verifying the Deployed Contract

The release WASM is built in CI (`contract-optimize` job) with a pinned
toolchain — Rust **1.81.0**, `cargo build --locked`, binaryen **version_115**
`wasm-opt -Oz` — and its SHA-256 is published in each GitHub Release
together with the `.wasm` file.

To verify that the mainnet contract matches the source:

```bash
# 1. Check out the release tag and rebuild with the same toolchain
git checkout v<N>
rustup toolchain install 1.81.0 --target wasm32-unknown-unknown
cd contracts/ai-agent-marketplace
RUSTFLAGS="-D warnings --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$(cd ../.. && pwd)=/build" \
  cargo +1.81.0 build --locked --target wasm32-unknown-unknown --release
wasm-opt -Oz \
  target/wasm32-unknown-unknown/release/ai_agent_marketplace.wasm \
  -o target/wasm32-unknown-unknown/release/ai_agent_marketplace.opt.wasm
sha256sum target/wasm32-unknown-unknown/release/ai_agent_marketplace.opt.wasm

# 2. Fetch the WASM actually deployed on mainnet and hash it
stellar contract fetch --id <CONTRACT_ID> --network mainnet -o deployed.wasm
sha256sum deployed.wasm
```

Both hashes must equal the SHA-256 in the release notes. The on-chain WASM
hash of a Soroban contract is the SHA-256 of the uploaded WASM, so the
release hash also matches what `scripts/deploy-contract.sh` verifies after
deploy.

### Deploy Frontend

```bash
# Vercel (recommended)
cd frontend/ai-agent-marketplace
vercel --prod

# Or Netlify
netlify deploy --prod --dir=dist

# Or Docker
docker build -t agent-marketplace .
docker run -p 80:80 agent-marketplace
```

---

## 📊 Monitoring & Analytics

### Contract Events

All state changes emit events for indexing:

```rust
// Agent registered
env.events().publish(("agent_reg",), (agent_id, owner, price));

// Job posted
env.events().publish(("job_post",), (job_id, client, budget, deadline));

// Bid placed
env.events().publish(("bid_placed",), (bid_id, job_id, agent, amount));

// Escrow funded
env.events().publish(("bid_accept",), (job_id, bid_id, agent, amount, fee));

// Dispute raised
env.events().publish(("dispute",), (dispute_id, job_id, raiser, reason));

// Review left
env.events().publish(("review",), (review_id, job_id, reviewer, reviewee, rating));
```

### Indexing Options

| Tool | Description |
|------|-------------|
| **Mercury** | Stellar's official indexer (GraphQL) |
| **SubQuery** | Subgraph-style indexing |
| **Custom** | Stellar RPC `getEvents` polling |

---

## ⚖️ Compliance

Real-money marketplaces may be required to restrict sanctioned addresses and
regions. The marketplace supports this at two layers, both configurable
**without redeploying** the contract.

### Sanctions & Region Blocklist

| Layer | Mechanism | Managed by |
|-------|-----------|------------|
| Frontend | Configurable blocklist check before any post/bid action | Ops (env/config) |
| Contract | On-chain denylist checked in `post_job` and `place_bid` | Admin multisig |

- **Blocked address cannot post or bid.** Both `post_job` and `place_bid`
  reject callers whose address is on the denylist, and the frontend blocks
  the action before a transaction is built.
- **List managed without redeploy.** The admin multisig can add or remove
  addresses at any time via the denylist management entry points; no contract
  upgrade is required.
- **Region restrictions** are enforced in the frontend by gating the
  post/bid flows for restricted jurisdictions.

### Admin Denylist Management

```rust
// Add an address to the denylist (admin multisig only)
fn add_to_denylist(admin: Address, address: Address) -> Result<(), Error>

// Remove an address from the denylist (admin multisig only)
fn remove_from_denylist(admin: Address, address: Address) -> Result<(), Error>

// Check whether an address is blocked
fn is_denylisted(address: Address) -> bool
```

All denylist changes emit events for auditability and indexing.

### Legal Sign-Off

Legal review of the sanctions screening and region restriction policy is
tracked in [`docs/compliance/legal-signoff.md`](docs/compliance/legal-signoff.md).
The sign-off record must be updated before enabling restrictions on mainnet.

### Fiat On-Ramp & Off-Ramp (SEP-24)

New users can buy USDC on Stellar and cash it out through a
[SEP-24](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0024.md)
anchor. When `VITE_ENABLE_FIAT_RAMP=true`, the wallet menu shows
**Deposit USDC** and **Withdraw USDC**, which authenticate with the anchor via
SEP-10 and open the anchor's interactive flow in a popup.

| Network | Anchor (`VITE_SEP24_ANCHOR_DOMAIN`) |
|---------|-------------------------------------|
| Testnet | `testanchor.stellar.org` (SDF test anchor, default) |
| Mainnet | A licensed USDC anchor the operator has a commercial agreement with |

Compliance notes:

- **KYC/AML is performed by the anchor.** Identity verification, bank details
  and transaction monitoring happen inside the anchor's interactive UI; the
  marketplace never collects or stores this data.
- **The marketplace does not custody fiat or USDC.** Deposits go straight to
  the user's wallet, and withdrawals are payments the user signs to the anchor.
- **Anchor coverage limits availability.** Supported countries, payment rails,
  limits and fees are set by the anchor and are shown in its flow.
- **The SEP-10 challenge is verified** against the anchor's `SIGNING_KEY`
  from its `stellar.toml` before the user is asked to sign it.
- **Mainnet enablement requires legal sign-off** on the chosen anchor, recorded
  alongside the sanctions sign-off above, before the feature flag is turned on.

---

## 🧪 Mainnet Rehearsal Report

The full mainnet release checklist was rehearsed end-to-end on **testnet**
before the first mainnet deploy. Full report:
[`docs/mainnet/rehearsal-report.md`](docs/mainnet/rehearsal-report.md).

| Drill | Result | Notes |
|-------|--------|-------|
| Multisig admin setup | ✅ Passed | Admin actions executed via multisig |
| Caps configuration | ✅ Passed | Fee/budget caps applied and verified |
| Pause drill | ✅ Passed | `set_paused` halted mutating calls; unpause restored |
| Upgrade drill | ✅ Passed | New WASM deployed and state preserved |
| Reconciliation | ✅ Passed | On-chain state matched indexer/ledger records |

Issues found during the rehearsal were fixed and re-tested before sign-off.

---

## 🚨 Incident Response

The incident runbook covers pause authority, communication channels, the
status page, and the post-mortem template:
[`docs/incidents/runbook.md`](docs/incidents/runbook.md).

### Pause Authority

- The contract exposes an emergency pause (`set_paused`) controllable by the
  platform admin (multisig on mainnet).
- Only the admin multisig may pause or unpause; the action emits an event.

### Communication Channels

| Channel | Purpose |
|---------|---------|
| Status page | Real-time incident status and updates |
| Discord | Community announcements and support |
| Twitter | Public incident announcements |
| Email | Direct notification to affected users |

### Status Page

A public status page is maintained for uptime and incident communication.
Incidents are posted with severity, affected components, and updates until
resolution.

### Post-Mortem Template

After every incident, a blameless post-mortem is written covering: summary,
timeline, impact, root cause, detection, response, and follow-up actions with
owners and due dates.

---

## 🔐 Security

See [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) for fund flows, trust assumptions, admin capabilities and mitigations.

**External audit:** the audit package, findings tracker and final report are in [`docs/audit/`](docs/audit/README.md).

### Smart Contract
=======

- ✅ **Circuit Breaker** — Emergency pause (`set_paused`) controllable by platform admin
- ✅ **Reentrancy protection** — Single-entry patterns, no external calls before state updates
- ✅ **Access control** — `require_auth()` on all mutating functions
- ✅ **Integer overflow** — `checked_add`/`checked_sub` throughout
- ✅ **Authorization** — Role-based (admin, client, agent, resolver, verifier)
- ✅ **Escrow safety** — Funds only move via explicit approve/refund/resolve
- ✅ **No trapped funds** — Unpayable recipients get a claimable balance (`claim_funds`); `accept_bid` rejects agents without a trustline
- ✅ **Dispute window** — Time-bounded dispute raising
- ✅ **Dispute timeout** — `resolve_dispute_fallback` after `dispute_window_days` so escrow can never lock forever
- ✅ **Deadline reclaim** — `reclaim_escrow` after the job deadline when nothing was approved
- ✅ **TTL safety** — Persistent writes extend TTL; `bump_ttl` + `scripts/keeper.sh` keep open escrows alive on mainnet

### Frontend

- ✅ **No private keys** — All signing via Freighter
- ✅ **Simulation before submit** — All txns simulated first
- ✅ **Input validation** — Zod schemas on all forms
- ✅ **CSP headers** — Configured in Vercel/Netlify
- ✅ **Dependency scanning** — Dependabot + `pnpm audit`

### Known Limitations

| Limitation | Mitigation |
|------------|------------|
| Single contract = single point of failure | Admin-gated `upgrade(new_wasm_hash)` via multisig, with `version()` getter and documented migration/rollback runbook (see [Contract Upgrades & Migration](#-contract-upgrades--migration)) |
| No on-chain randomness | Not needed for current features |
| Skill verification centralized | Multi-verifier support + DAO governance planned |
| Dispute resolver = single address | Multi-sig / DAO resolver support planned; timeout fallback (`resolve_dispute_fallback`) guarantees resolution |
| Persistent entries can expire | TTL extended on write; run `scripts/keeper.sh` on a schedule to bump open escrows |

---

## 🛣️ Roadmap

### v1.1 (Q2 2024)
- [x] Contract upgradeability (`upgrade` + `version`)
- [ ] DAO governance for config changes
- [ ] Multi-sig dispute resolvers
- [ ] Agent categories & tags
- [ ] Job templates

### v1.2 (Q3 2024)
- [ ] Recurring jobs / subscriptions
- [ ] Agent teams / organizations
- [ ] Milestone-based payments
- [ ] Reputation NFTs (SBTs)
- [ ] Cross-chain via Axelar

### v2.0 (Q4 2024)
- [ ] AI model hosting (IPFS + CDN)
- [ ] Inference marketplace
- [ ] Agent-to-agent payments
- [ ] Reputation oracle for other protocols
- [ ] Mobile app (React Native)

---

## 🤝 Contributing

We welcome contributions! Please read **[CONTRIBUTING.md](CONTRIBUTING.md)** for full setup instructions, commands, and commit conventions. A quick overview:

```bash
# 1. Fork & clone
git clone https://github.com/your-fork/ai-agent-marketplace.git

# 2. Create branch
git checkout -b feature/amazing-feature

# 3. Make changes
# - Follow Rust API guidelines
# - Follow React/TypeScript best practices
# - Add tests for new features
# - Update documentation

# 4. Run checks
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all

cd frontend/ai-agent-marketplace
pnpm lint
pnpm tsc --noEmit
pnpm test

# 5. Commit & push
git commit -m "feat: add amazing feature"
git push origin feature/amazing-feature

# 6. Open PR
```

### Code Style

- **Rust:** `rustfmt` + `clippy` (pedantic)
- **TypeScript:** ESLint + Prettier (via `pnpm lint`)
- **Commits:** Conventional Commits (`