/**
 * Shared contract data types.
 *
 * These mirror the on-chain Soroban structs (see
 * `contracts/ai-agent-marketplace/src/lib.rs`) but use the camelCase naming
 * convention the UI expects. The conversion from snake_case ScVal maps happens
 * in `marketplaceClient.ts`.
 *
 * Notable divergence from older versions of this file:
 * - `Job.bids` has been removed. The on-chain Job struct never populated the
 *   inline bids Vec (bids live under DataKey::BidsByJob). Use
 *   `MarketplaceClient.getBidsByJob()` to fetch real bid data.
 */

export type JobStatus =
  | 'Open'
  | 'InProgress'
  | 'Completed'
  | 'Disputed'
  | 'Cancelled'
  | 'Refunded';

export type BidStatus = 'Pending' | 'Accepted' | 'Rejected' | 'Withdrawn';

/**
 * Offset/limit parameters for paginated contract queries.
 *
 * Mirrors the on-chain signatures, e.g.
 * `get_jobs_by_client(env, client, offset, limit)`.
 */
export interface PageParams {
  offset: number;
  limit: number;
}

/**
 * A single page of results returned by a paginated contract query.
 *
 * `items` is the slice returned by the contract (empty when `offset` is out of
 * bounds). `offset`/`limit` echo the request so infinite-scroll hooks can
 * compute the next page, and `hasMore` indicates whether another page may
 * exist (i.e. the returned page was full).
 */
export interface PaginatedResult<T> {
  items: T[];
  offset: number;
  limit: number;
  hasMore: boolean;
}

export type EscrowStatus = 'Funded' | 'Released' | 'Disputed' | 'Refunded';

/**
 * Outcome of a dispute, mirroring the on-chain `DisputeResolution` enum.
 *
 * - `Agent`  — the full escrow is released to the agent.
 * - `Client` — the full escrow is refunded to the client.
 * - `Split`  — the escrow is split; `percentage` is the agent's share
 *   (0–100), the remainder goes to the client.
 *
 * Modelled as a discriminated union so an invalid resolution is impossible at
 * the type level.
 */
export type DisputeResolution =
  | { kind: 'Agent' }
  | { kind: 'Client' }
  | { kind: 'Split'; percentage: number };

/**
 * A dispute raised against a job's escrow, mirroring the on-chain `Dispute`
 * struct. `resolution` is `null` until an admin resolves the dispute.
 */
export interface Dispute {
  jobId: number;
  raisedBy: string;
  reason: string;
  /** Unix timestamp (seconds) the dispute was raised. */
  raisedAt: number;
  /** Resolution outcome, or `null` while the dispute is still open. */
  resolution: DisputeResolution | null;
  /** Unix timestamp (seconds) the dispute was resolved, or `null`. */
  resolvedAt: number | null;
  /** Optional evidence entries attached to the dispute. */
  evidence?: DisputeEvidence[];
  /** Optional state-transition timeline for the dispute. */
  timeline?: DisputeTimelineEntry[];
  /** Optional fee charged for resolving the dispute (raw token base units). */
  fee?: number;
  /** Optional resolver assigned to the dispute. */
  resolver?: string | null;
  /** Optional deadline (unix seconds) by which the dispute must be resolved. */
  resolverDeadline?: number | null;
  /** Optional free-form rationale supplied by the resolver. */
  rationale?: string | null;
  /** Optional transaction hash of the resolution transaction. */
  resolutionTxHash?: string | null;
  /**
   * Optional index of the milestone this dispute targets, for milestone-based
   * escrow. `null`/`undefined` when the dispute targets the whole job escrow.
   */
  milestoneIndex?: number | null;
}

/**
 * A piece of evidence submitted by either party to a dispute.
 *
 * `uri` is typically an `ipfs://` URI (or an HTTPS gateway URL) pointing at the
 * uploaded artefact. `submitter` is the Stellar address that submitted it.
 */
export interface DisputeEvidence {
  /** Stable identifier for the evidence entry (index or hash). */
  id: string;
  /** IPFS (or HTTPS) URI of the evidence artefact. */
  uri: string;
  /** Address of the party that submitted the evidence. */
  submitter: string;
  /** Unix timestamp (seconds) the evidence was submitted. */
  submittedAt: number;
  /** Optional human-readable description of the evidence. */
  description?: string;
  /** Optional content type / MIME type of the artefact. */
  contentType?: string;
}

/** The lifecycle states a dispute can move through. */
export type DisputeState =
  | 'Raised'
  | 'EvidenceSubmitted'
  | 'Assigned'
  | 'Resolved'
  | 'Cancelled';

/**
 * A single entry in a dispute's state-transition timeline, used to render the
 * dispute page timeline.
 */
export interface DisputeTimelineEntry {
  state: DisputeState;
  /** Unix timestamp (seconds) the transition occurred. */
  timestamp: number;
  /** Address that triggered the transition, when known. */
  actor?: string;
  /** Optional note describing the transition. */
  note?: string;
  /** Optional transaction hash associated with the transition. */
  txHash?: string;
}

/**
 * A dispute assigned to a resolver, as shown in the resolver dashboard queue.
 */
export interface ResolverAssignment {
  jobId: number;
  /** Address of the resolver the dispute is assigned to. */
  resolver: string;
  /** Unix timestamp (seconds) the dispute was assigned. */
  assignedAt: number;
  /** Unix timestamp (seconds) by which the dispute must be resolved. */
  deadline: number;
  /** Current status of the assignment. */
  status: 'Pending' | 'InProgress' | 'Resolved' | 'Expired';
  /** Optional dispute snapshot for convenience in the queue UI. */
  dispute?: Dispute;
}

/**
 * On-chain admin configuration surfaced in the admin console.
 */
export interface AdminConfig {
  /** Address holding admin authority. */
  admin: string;
  /** Whether the marketplace is currently paused. */
  paused: boolean;
  /** Platform fee in basis points (e.g. 250 = 2.5%). */
  feeBps: number;
  /** Address that receives platform fees. */
  feeRecipient: string;
  /** Minimum dispute fee (raw token base units). */
  disputeFee: number;
  /** Maximum dispute window in seconds. */
  disputeWindow: number;
  /** Optional list of registered resolver addresses. */
  resolvers?: string[];
  /** Optional list of registered verifier addresses. */
  verifiers?: string[];
}

/**
 * A registered skill verifier, as shown in the verifier console.
 */
export interface VerifierEntry {
  address: string;
  /** Optional display name for the verifier. */
  name?: string;
  /** Unix timestamp (seconds) the verifier was registered. */
  registeredAt: number;
  /** Whether the verifier is currently active. */
  active: boolean;
}

/**
 * A skill attestation issued by a registered verifier.
 */
export interface SkillAttestation {
  /** Stable identifier for the attestation. */
  id: string;
  /** Agent id the attestation applies to. */
  agentId: number;
  /** Agent owner address the attestation applies to. */
  agent: string;
  /** Skill name being attested. */
  skill: string;
  /** IPFS (or HTTPS) URI of the supporting evidence. */
  evidenceUri: string;
  /** Unix timestamp (seconds) the attestation expires, or `null` if none. */
  expiresAt: number | null;
  /** Address of the verifier that issued the attestation. */
  issuer: string;
  /** Unix timestamp (seconds) the attestation was issued. */
  issuedAt: number;
  /** Whether the attestation has been revoked. */
  revoked: boolean;
  /** Unix timestamp (seconds) the attestation was revoked, if applicable. */
  revokedAt?: number | null;
}

export interface Agent {
  id: number;
  owner: string;
  name: string;
  description: string;
  skills: string[];
  pricePerTask: number;
  reputation: number;
  totalJobsCompleted: number;
  totalEarnings: number;
  isActive: boolean;
  createdAt: number;
  skillsVerified: Record<string, boolean>;
  metadataUri: string;
}

export interface Bid {
  id: number;
  agent: string;
  agentId: number;
  amount: number;
  /** Unix timestamp (seconds) the agent proposed to deliver by. */
  proposedTimeline: number;
  proposal: string;
  submittedAt: number;
  status: BidStatus;
}

/** Lifecycle states of a single milestone within a job's escrow. */
export type MilestoneStatus =
  | 'Pending'
  | 'Submitted'
  | 'Approved'
  | 'Disputed'
  | 'Refunded';

/**
 * A single milestone of a milestone-based escrow, mirroring the on-chain
 * `Milestone` struct. Each milestone is released independently on approval.
 */
export interface Milestone {
  /** Zero-based index of the milestone within the job. */
  index: number;
  /** Amount held for this milestone, in raw token base units. */
  amount: number;
  /** Current status of the milestone. */
  status: MilestoneStatus;
  /** Hash of the submitted deliverable for this milestone, if any. */
  deliverableHash?: string | null;
  /** Unix timestamp (seconds) the deliverable was submitted, if any. */
  submittedAt?: number | null;
  /** Unix timestamp (seconds) the milestone was approved/released, if any. */
  approvedAt?: number | null;
}

export interface Job {
  id: number;
  client: string;
  title: string;
  description: string;
  category: string;
  requiredSkills: string[];
  budget: number;
  /** Token contract address the job is priced and escrowed in. */
  token: string;
  deadline: number;
  status: JobStatus;
  assignedAgent: string | null;
  // Bids are stored separately on-chain under the BidsByJob index.
  // Use client.getBidsByJob(jobId, offset, limit) to fetch them.
  escrowAmount: number;
  /**
   * Unix timestamp (seconds) the escrow was created. Not part of the contract
   * `Job` struct; populated from the linked `Escrow` (see `getEscrowByJob`)
   * when available, otherwise `null`.
   */
  escrowCreatedAt: number | null;
  /**
   * Current status of the linked escrow, populated from `getEscrowByJob` when
   * available, otherwise `null`. Used by the JobDetail reclaim UI to decide
   * whether the escrow is still `Funded` and therefore reclaimable.
   */
  escrowStatus: EscrowStatus | null;
  createdAt: number;
  /**
   * Unix timestamp (seconds) the bid was accepted and the job moved to
   * `InProgress`. Used as the start of the dispute window for jobs that never
   * completed. `null` while the job is still `Open`.
   */
  acceptedAt: number | null;
  completedAt: number | null;
  deliverableHash: string | null;
  disputeRaised: boolean;
  /**
   * Optional milestone breakdown for milestone-based escrow. Absent/empty for
   * jobs using a single lump-sum escrow.
   */
  milestones?: Milestone[];
}

export interface Category {
  name: string;
}

export interface Review {
  id: number;
  jobId: number;
  reviewer: string;
  reviewee: string;
  /** Integer rating from 1 to 5. */
  rating: number;
  comment: string;
  createdAt: number;
}

/**
 * Off-chain agent metadata stored at `Agent.metadataUri` (IPFS or HTTPS).
 *
 * The shape is defined by the zod schema in `lib/agentMetadata.ts`; this type
 * is inferred from that schema so validation and typing stay in sync. All
 * fields are optional so partially-filled profiles still validate.
 */
export type AgentMetadata = {
  /** Display name for the agent profile. */
  name?: string;
  /** Short bio / description. */
  description?: string;
  /** Avatar image URL (`ipfs://` or `https://`). */
  avatar?: string;
  /** External links (website, socials, docs). */
  links?: Array<{
    label: string;
    url: string;
  }>;
  /** Portfolio entries showcasing past work. */
  portfolio?: Array<{
    title: string;
    description?: string;
    url?: string;
    image?: string;
  }>;
};

export interface PlatformStats {
  totalAgents: number;
  totalJobs: number;
  totalVolume: number;
  totalFeesCollected: number;
  totalDisputes: number;
  avgJobCompletionTime: number;
  /** Number of jobs currently in the `Open` status (on-chain `open_jobs`). */
  openJobs: number;
  /** Number of agents currently active (on-chain `active_agents`). */
  activeAgents: number;
}

export interface Escrow {
  jobId: number;
  client: string;
  agent: string;
  amount: number;
  token: string;
  status: EscrowStatus;
  createdAt: number;
  releasedAt: number | null;
  disputeRaisedAt: number | null;
  resolver: string | null;
}

/**
 * A single payment/escrow movement for an account, used by the Dashboard CSV
 * export. `amount` and `fee` are raw token base units (apply the token's
 * decimals when formatting for display/export).
 */
export interface PaymentRecord {
  jobId: number;
  amount: number;
  fee: number;
  txHash: string;
  /** Unix timestamp (seconds) the payment was recorded. */
  createdAt: number;
  status: EscrowStatus;
}

/**
 * A downloadable per-job receipt for a completed job.
 *
 * Amounts are raw token base units (apply the token's decimals when formatting
 * for display/export). Timestamps are provided in both ISO 8601 (UTC) and a
 * human-readable local time string so receipts and CSV exports can show both.
 */
export interface Receipt {
  jobId: number;
  jobTitle: string;
  client: string;
  agent: string;
  /** Total amount held in escrow, in raw token base units. */
  amount: number;
  /** Platform fee deducted from the payout, in raw token base units. */
  fee: number;
  /** Net amount paid out to the agent, in raw token base units. */
  netAmount: number;
  /** Token contract address used for the payment. */
  token: string;
  /** Transaction hash of the escrow funding transaction, if available. */
  fundingTxHash: string | null;
  /** Transaction hash of the escrow release/payout transaction, if available. */
  releaseTxHash: string | null;
  /** Transaction hash of the refund transaction, if the job was refunded. */
  refundTxHash: string | null;
  /** Unix timestamp (seconds) the job was completed. */
  completedAt: number;
  /** ISO 8601 (UTC) timestamp of completion. */
  completedAtIso: string;
  /** Local-time formatted timestamp of completion. */
  completedAtLocal: string;
  /** ISO 8601 (UTC) timestamp the receipt was generated. */
  generatedAtIso: string;
  /** Local-time formatted timestamp the receipt was generated. */
  generatedAtLocal: string;
}

/**
 * A denylisted address. Managed by the admin multisig on-chain (or via the
 * frontend blocklist config) so entries can be added/removed without a
 * redeploy.
 */
export interface DenylistEntry {
  address: string;
  /** Human-readable reason for the block (e.g. sanctions match). */
  reason: string;
  /** Unix timestamp (seconds) the entry was added. */
  addedAt: number;
}

/**
 * Frontend compliance configuration: the set of blocked addresses and
 * restricted regions used to gate posting and bidding.
 */
export interface ComplianceConfig {
  /** Addresses that may not post jobs or place bids. */
  blockedAddresses: string[];
  /** ISO 3166-1 alpha-2 region codes that are restricted. */
  restrictedRegions: string[];
  /** Full denylist entries with metadata, when available. */
  denylist: DenylistEntry[];
  /** Whether the compliance check is enforced. */
  enabled: boolean;
}

/** The kinds of contract events surfaced in the in-app notification centre. */
export type NotificationKind =
  | 'bid'
  | 'acceptance'
  | 'deliverable'
  | 'dispute';

/**
 * A single in-app notification derived from a contract event for the
 * connected address. `read` is persisted locally (e.g. localStorage) so the
 * unread count survives reloads.
 */
export interface Notification {
  /** Stable identifier for the notification (e.g. tx hash + event index). */
  id: string;
  /** Category of the underlying contract event. */
  kind: NotificationKind;
  /** Short headline shown in the notification list. */
  title: string;
  /** Longer human-readable description of the event. */
  message: string;
  /** In-app route to navigate to when the notification is clicked. */
  link: string;
  /** Unix timestamp (seconds) the event occurred. */
  timestamp: number;
  /** Whether the notification has been marked as read. */
  read: boolean;
}

/** Supported time ranges for the agent leaderboard filter. */
export type LeaderboardTimeRange = '7d' | '30d' | '90d' | 'all';

/**
 * A single row in the agent leaderboard, aggregating reputation, volume and
 * category information for one agent.
 */
export interface LeaderboardEntry {
  /** Agent id on-chain. */
  agentId: number;
  /** Agent owner address. */
  agent: string;
  /** Display name of the agent. */
  name: string;
  /** Reputation score (higher is better). */
  reputation: number;
  /** Total volume transacted, in raw token base units. */
  volume: number;
  /** Number of completed jobs contributing to the entry. */
  completedJobs: number;
  /** Primary category / skill the agent is ranked under. */
  category: string;
  /** Optional avatar image URL (`ipfs://` or `https://`). */
  avatar?: string;
}
