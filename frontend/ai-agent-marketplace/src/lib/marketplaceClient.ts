/**
 * Typed client for the AI Agent Marketplace Soroban contract.
 *
 * Wraps `StellarContext.invokeContract` (a raw `Contract.call` + simulate)
 * with typed, camelCase methods that build the ScVal arguments and decode the
 * returned ScVal into the plain TypeScript types from `./types`.
 *
 * Decoding notes
 * --------------
 * `scValToNative` recursively converts an ScVal tree to native JS values:
 *   - structs (ScvMap)  -> plain object keyed by the Rust field name (snake_case)
 *   - Vec<T>            -> JS array
 *   - Option<T>         -> `null` (None) or the value / a 1-element array (Some)
 *   - u32               -> number
 *   - u64 / i128        -> bigint
 *   - Address           -> string (G.../C...)
 *   - Map<K, V>          -> plain object (or JS Map, handled either way)
 *
 * Unit enums (e.g. `JobStatus`) and `Result<T, E>` are encoded as a Vec whose
 * first element is the variant discriminant (u32) and second is the variant
 * name (Symbol). We therefore normalise:
 *   - unit enum  -> `[u32, "Open"]`        -> "Open"
 *   - Result Ok -> `[u32, "Ok",  payload]` -> payload
 *   - Result Err -> `[u32, "Err", error]`   -> throws
 *
 * The mappers below are defensive so they keep working regardless of minor
 * differences in how the SDK exposes Option / enum values.
 */

import { nativeToScVal, scValToNative, xdr } from '@stellar/stellar-sdk';
import type {
  Agent,
  Attestation,
  Bid,
  Dispute,
  DisputeEvidence,
  Escrow,
  Job,
  PaymentRecord,
  PlatformConfig,
  PlatformStats,
  Review,
} from './types';

/** Kinds of contract events surfaced in the in-app notification centre. */
export type MarketplaceEventType =
  | 'BidPlaced'
  | 'BidAccepted'
  | 'DeliverableSubmitted'
  | 'DisputeRaised';

/** A decoded, address-relevant marketplace contract event. */
export interface MarketplaceEvent {
  /** Stable id for de-duplication / read-state persistence. */
  id: string;
  type: MarketplaceEventType;
  /** Ledger sequence the event was emitted in. */
  ledger: number;
  /** ISO timestamp of the ledger close (when available). */
  timestamp: string;
  /** Job the event relates to (when applicable). */
  jobId: number | null;
  /** Dispute the event relates to (when applicable). */
  disputeId: number | null;
  /** Address that triggered the event (when available). */
  actor: string | null;
  /** Address the event is relevant to (the queried address). */
  address: string;
  /** Raw topic/event name as emitted by the contract. */
  contractEvent: string;
}

/** Minimal shape of a Stellar RPC `getEvents` response entry. */
export interface RawContractEvent {
  type?: string;
  ledger?: number;
  ledgerClosedAt?: string;
  contractId?: string;
  id?: string;
  pagingToken?: string;
  topic?: unknown[];
  value?: unknown;
  inSuccessfulContractCall?: boolean;
}

/** Fetches raw contract events for the marketplace contract. */
export type FetchEventsFn = (params: {
  contractId: string;
  startLedger?: number;
  cursor?: string;
  limit?: number;
}) => Promise<{ events: RawContractEvent[]; latestLedger?: number; cursor?: string }>;

export type InvokeFn = (
  method: string,
  ...args: xdr.ScVal[]
) => Promise<xdr.ScVal | null>;

/** Signs a transaction XDR (e.g. via Freighter) and returns the signed XDR. */
export type SignFn = (xdr: string) => Promise<string>;

/** Builds, signs and submits a real transaction invoking `method`. */
export type SendFn = (
  method: string,
  args: xdr.ScVal[],
  publicKey: string,
  signTransaction: SignFn,
) => Promise<xdr.ScVal | null>;

// ── argument builders ────────────────────────────────────────────────────────
const u32 = (n: number): xdr.ScVal => nativeToScVal(n, { type: 'u32' });
const u64 = (n: number | bigint): xdr.ScVal =>
  nativeToScVal(BigInt(n), { type: 'u64' });
const u32 = (n: number): xdr.ScVal => nativeToScVal(n, { type: 'u32' });
const i128 = (n: number | bigint | string): xdr.ScVal =>
  nativeToScVal(BigInt(n), { type: 'i128' });
const addr = (a: string): xdr.ScVal => nativeToScVal(a, { type: 'address' });
const str = (s: string): xdr.ScVal => nativeToScVal(s, { type: 'string' });
const strVec = (arr: string[]): xdr.ScVal => nativeToScVal(arr, { type: 'vec<string>' });
const addrVec = (arr: string[]): xdr.ScVal => nativeToScVal(arr, { type: 'vec' });
const bytes32 = (b: Uint8Array): xdr.ScVal => nativeToScVal(b, { type: 'bytes' });
const bool = (b: boolean): xdr.ScVal => nativeToScVal(b, { type: 'bool' });

// ── low-level decoding helpers ───────────────────────────────────────────────
/* eslint-disable @typescript-eslint/no-explicit-any */
type Native = any;

function toNum(v: Native): number {
  if (v === null || v === undefined) return 0;
  if (typeof v === 'number') return v;
  if (typeof v === 'bigint') return Number(v);
  if (typeof v === 'string' && v !== '') return Number(v);
  return 0;
}

function toStr(v: Native): string {
  if (v === null || v === undefined) return '';
  return String(v);
}

function toBool(v: Native): boolean {
  return Boolean(v);
}

function toStringArray(v: Native): string[] {
  if (!Array.isArray(v)) return [];
  return v.map((x) => toStr(x));
}

function toBoolRecord(v: Native): Record<string, boolean> {
  const out: Record<string, boolean> = {};
  if (v instanceof Map) {
    for (const [k, val] of (v as Map<Native, Native>).entries()) {
      out[String(k)] = toBool(val);
    }
    return out;
  }
  if (v && typeof v === 'object') {
    for (const [k, val] of Object.entries(v)) {
      out[String(k)] = toBool(val);
    }
  }
  return out;
}

function toIdArray(v: Native): number[] {
  if (!Array.isArray(v)) return [];
  return v.map((x) => toNum(x));
}

function toHex(v: Native): string {
  if (v === null || v === undefined) return '';
  if (typeof v === 'string') return v;
  if (v instanceof Uint8Array || (typeof Buffer !== 'undefined' && Buffer.isBuffer(v))) {
    const bytes = Array.from(v as Uint8Array);
    return '0x' + bytes.map((b) => b.toString(16).padStart(2, '0')).join('');
  }
  return String(v);
}

/**
 * Decode an `Option<T>` value. Handles None (null / undefined / empty array)
 * and Some (the value directly, or a 1-element array wrapping it).
 */
function optionVal<T>(v: Native, mapFn: (x: Native) => T): T | null {
  if (v === null || v === undefined) return null;
  if (Array.isArray(v)) {
    if (v.length === 0) return null;
    if (v.length === 1) return mapFn(v[0]);
    // Unexpected shape for an Option; treat the whole thing as the value.
    return mapFn(v);
  }
  return mapFn(v);
}

/**
 * Decode a unit enum variant. Unit enums serialise as `[u32, Symbol("Name")]`.
 * If the SDK already returns a string we use it directly; if only a numeric
 * discriminant is present we fall back to "" (callers default to a safe label).
 */
function enumVal(v: Native): string {
  if (v === null || v === undefined) return '';
  if (typeof v === 'string') return v;
  if (Array.isArray(v)) {
    for (const el of v) {
      if (typeof el === 'string') return el;
    }
  }
  return '';
}

/**
 * Unwrap a `Result<T, E>`. Returns the Ok payload, or throws for Err.
 * Only applies to the top-level return of the Result-returning getters.
 */
function unwrapResult(v: Native): Native {
  if (Array.isArray(v) && v.length >= 3) {
    const tag = v[1];
    if (tag === 'Ok') return v[2];
    if (tag === 'Err') {
      const err = v[2];
      const name = enumVal(err) || 'UnknownError';
      throw new Error(contractErrorMessage(name));
    }
  }
  return v;
}

// ── contract error messages ───────────────────────────────────────────────────
/** Discriminants of the contract's `Error` enum (contracts/.../lib.rs). */
const CONTRACT_ERROR_NAMES: Record<number, string> = {
  1: 'NotInitialized',
  2: 'AlreadyInitialized',
  3: 'Unauthorized',
  4: 'AgentNotFound',
  5: 'AgentAlreadyExists',
  6: 'AgentNotActive',
  7: 'JobNotFound',
  8: 'JobNotOpen',
  9: 'JobNotInProgress',
  10: 'JobNotCompleted',
  11: 'JobAlreadyAssigned',
  12: 'InsufficientBudget',
  13: 'BidNotFound',
  14: 'BidNotPending',
  15: 'BidAlreadyExists',
  16: 'InsufficientBidAmount',
  17: 'BidTooLow',
  18: 'AgentReputationTooLow',
  19: 'InsufficientSkills',
  20: 'SkillNotVerified',
  21: 'EscrowNotFound',
  22: 'EscrowNotFunded',
  23: 'EscrowAlreadyReleased',
  24: 'EscrowNotDisputed',
  25: 'InsufficientEscrowBalance',
  26: 'InvalidDeadline',
  27: 'InvalidBudget',
  28: 'InvalidRating',
  29: 'ReviewNotFound',
  30: 'AlreadyReviewed',
  31: 'DisputeNotFound',
  32: 'DisputeNotOpen',
  33: 'DisputeWindowExpired',
  34: 'UnauthorizedResolver',
  35: 'InvalidToken',
  36: 'InsufficientBalance',
  37: 'TransferFailed',
  38: 'EscrowExpired',
  39: 'JobExpired',
  40: 'InvalidSkill',
  41: 'SkillAlreadyVerified',
  42: 'VerifierNotAuthorized',
  43: 'VerificationExpired',
  44: 'PlatformNotInitialized',
  45: 'InvalidConfig',
  46: 'JobCancelled',
  47: 'AlreadyDisputed',
  48: 'DisputeResolved',
  49: 'EscrowAlreadyRefunded',
  50: 'InvalidDisputeEvidence',
  51: 'ContractPaused',
  52: 'CannotBidOnOwnJob',
  53: 'AddressBlocked',
  54: 'InvalidResolution',
  55: 'InvalidSplit',
  62: 'InvalidCategory',
  63: 'CategoryNotFound',
  64: 'CategoryAlreadyExists',
};

/** Human-readable text for each contract `Error` variant. */
const CONTRACT_ERROR_MESSAGES: Record<string, string> = {
  NotInitialized: 'The marketplace contract has not been initialized.',
  AlreadyInitialized: 'The marketplace contract is already initialized.',
  Unauthorized: 'You are not authorized to perform this action.',
  AgentNotFound: 'Agent not found.',
  AgentAlreadyExists: 'This wallet already has a registered agent.',
  AgentNotActive: 'This agent is not active.',
  JobNotFound: 'Job not found.',
  JobNotOpen: 'This job is no longer open.',
  JobNotInProgress: 'This job is not in progress.',
  JobNotCompleted: 'This job has not been completed yet.',
  JobAlreadyAssigned: 'This job has already been assigned.',
  InsufficientBudget: 'The job budget is too low.',
  BidNotFound: 'Bid not found.',
  BidNotPending: 'This bid is no longer pending.',
  BidAlreadyExists: 'You have already placed a bid on this job.',
  InsufficientBidAmount: 'The bid amount is too low.',
  BidTooLow: 'The bid amount is below the minimum allowed.',
  AgentReputationTooLow: 'Your agent reputation is too low for this job.',
  InsufficientSkills: 'Your agent does not have the skills required for this job.',
  SkillNotVerified: 'A required skill has not been verified.',
  SkillVerificationRequired: 'A required skill must be verified before you can bid.',
  EscrowNotFound: 'Escrow not found for this job.',
  EscrowNotFunded: 'The escrow for this job is not funded.',
  EscrowAlreadyReleased: 'The escrow for this job has already been released.',
  EscrowNotDisputed: 'The escrow for this job is not under dispute.',
  InsufficientEscrowBalance: 'The escrow balance is insufficient.',
  InvalidDeadline: 'The deadline is invalid.',
  InvalidBudget: 'The budget is invalid.',
  InvalidRating: 'The rating must be between 1 and 5.',
  ReviewNotFound: 'Review not found.',
  AlreadyReviewed: 'You have already reviewed this job.',
  DisputeNotFound: 'Dispute not found.',
  DisputeNotOpen: 'This dispute is not open.',
  DisputeWindowExpired: 'The dispute window for this job has expired.',
  UnauthorizedResolver: 'You are not authorized to resolve this dispute.',
  InvalidToken: 'The payment token is invalid.',
  InsufficientBalance: 'Your USDC balance is too low for this transaction.',
  TransferFailed: 'The USDC transfer failed.',
  EscrowExpired: 'The escrow for this job has expired.',
  JobExpired: 'This job has expired.',
  InvalidSkill: 'The skill is invalid.',
  SkillAlreadyVerified: 'This skill is already verified.',
  VerifierNotAuthorized: 'You are not an authorized skill verifier.',
  VerificationExpired: 'The skill verification has expired.',
  PlatformNotInitialized: 'The platform has not been initialized.',
  InvalidConfig: 'The platform configuration is invalid.',
  JobCancelled: 'This job has been cancelled.',
  AlreadyDisputed: 'A dispute has already been raised for this job.',
  DisputeResolved: 'This dispute has already been resolved.',
  EscrowAlreadyRefunded: 'The escrow for this job has already been refunded.',
  InvalidDisputeEvidence: 'The dispute evidence is invalid.',
  ContractPaused: 'The marketplace is temporarily paused.',
  CannotBidOnOwnJob: 'You cannot bid on your own job.',
  AddressBlocked: 'This wallet address is blocked by compliance policy.',
  InvalidResolution: 'The dispute resolution is invalid.',
  InvalidSplit: 'The split percentage is invalid (must be between 0 and 100).',
  InvalidCategory: 'Choose a valid job category.',
  CategoryNotFound: 'This job category is not available.',
  CategoryAlreadyExists: 'This category already exists.',
};

/** Readable message for a contract `Error` variant name or numeric code. */
export function contractErrorMessage(nameOrCode: string | number): string {
  const name =
    typeof nameOrCode === 'number' ? CONTRACT_ERROR_NAMES[nameOrCode] : nameOrCode;
  return (name && CONTRACT_ERROR_MESSAGES[name]) || `Contract error: ${name || nameOrCode}`;
}

/**
 * Translate an RPC simulation error string (e.g. `HostError: Error(Contract, #8)`)
 * into a readable message. Falls back to the raw error when no contract error
 * code is present.
 */
export function describeSimulationError(error: string): string {
  const code = parseContractErrorCode(error);
  if (code !== null) return describeContractError(error);
  return `Simulation failed: ${error}`;
}

// ── struct mappers ────────────────────────────────────────────────────────────
function mapAgent(raw: Native): Agent {
  return {
    id: toNum(raw.id),
    owner: toStr(raw.owner),
    name: toStr(raw.name),
    description: toStr(raw.description),
    skills: toStringArray(raw.skills),
    pricePerTask: toNum(raw.price_per_task),
    reputation: toNum(raw.reputation),
    totalJobsCompleted: toNum(raw.total_jobs_completed),
    totalEarnings: toNum(raw.total_earnings),
    isActive: toBool(raw.is_active),
    createdAt: toNum(raw.created_at),
    skillsVerified: toBoolRecord(raw.skills_verified),
    metadataUri: toStr(raw.metadata_uri),
  };
}

function mapBid(raw: Native): Bid {
  return {
    id: toNum(raw.id),
    agent: toStr(raw.agent),
    agentId: toNum(raw.agent_id),
    amount: toNum(raw.amount),
    proposedTimeline: toNum(raw.proposed_timeline),
    proposal: toStr(raw.proposal),
    submittedAt: toNum(raw.submitted_at),
    status: (enumVal(raw.status) as Bid['status']) || 'Pending',
  };
}

function mapJob(raw: Native): Job {
  return {
    id: toNum(raw.id),
    client: toStr(raw.client),
    title: toStr(raw.title),
    description: toStr(raw.description),
    category: toStr(raw.category),
    requiredSkills: toStringArray(raw.required_skills),
    budget: toNum(raw.budget),
    deadline: toNum(raw.deadline),
    status: (enumVal(raw.status) as Job['status']) || 'Open',
    assignedAgent: optionVal<string>(raw.assigned_agent, toStr),
    escrowAmount: toNum(raw.escrow_amount),
    escrowCreatedAt: null, // set separately from the linked Escrow if fetched
    createdAt: toNum(raw.created_at),
    completedAt: optionVal<number>(raw.completed_at, toNum),
    deliverableHash: optionVal<string>(raw.deliverable_hash, toHex),
    disputeRaised: toBool(raw.dispute_raised),
  };
}

function mapReview(raw: Native): Review {
  return {
    id: toNum(raw.id),
    jobId: toNum(raw.job_id),
    reviewer: toStr(raw.reviewer),
    reviewee: toStr(raw.reviewee),
    rating: toNum(raw.rating),
    comment: toStr(raw.comment),
    createdAt: toNum(raw.created_at),
  };
}

function mapPlatformStats(raw: Native): PlatformStats {
  return {
    totalAgents: toNum(raw.total_agents),
    totalJobs: toNum(raw.total_jobs),
    totalVolume: toNum(raw.total_volume),
    totalFeesCollected: toNum(raw.total_fees_collected),
    totalDisputes: toNum(raw.total_disputes),
    avgJobCompletionTime: toNum(raw.avg_job_completion_time),
    // Live counters (default 0 for contracts predating these fields).
    openJobs: toNum(raw.open_jobs),
    activeAgents: toNum(raw.active_agents),
  };
}

function mapEscrow(raw: Native): Escrow {
  return {
    jobId: toNum(raw.job_id),
    client: toStr(raw.client),
    agent: toStr(raw.agent),
    amount: toNum(raw.amount),
    token: toStr(raw.token),
    status: (enumVal(raw.status) as Escrow['status']) || 'Funded',
    createdAt: toNum(raw.created_at),
    releasedAt: optionVal<number>(raw.released_at, toNum),
    disputeRaisedAt: optionVal<number>(raw.dispute_raised_at, toNum),
    resolver: optionVal<string>(raw.resolver, toStr),
  };
}

/**
 * Dispute resolution chosen by the resolver. Encoded on-chain as the
 * `DisputeResolution` enum: `Agent`, `Client`, or `Split(percentage)`.
 */
export type DisputeResolution =
  | { type: 'Agent' }
  | { type: 'Client' }
  | { type: 'Split'; percentage: number };

/** Encode a `DisputeResolution` as the contract's enum ScVal. */
function encodeDisputeResolution(resolution: DisputeResolution): xdr.ScVal {
  switch (resolution.type) {
    case 'Agent':
      return nativeToScVal({ Agent: undefined }, { type: 'enum' });
    case 'Client':
      return nativeToScVal({ Client: undefined }, { type: 'enum' });
    case 'Split': {
      const pct = resolution.percentage;
      if (!Number.isInteger(pct) || pct < 0 || pct > 100) {
        throw new Error(contractErrorMessage('InvalidSplit'));
      }
      return nativeToScVal({ Split: pct }, { type: 'enum' });
    }
    default:
      throw new Error(contractErrorMessage('InvalidResolution'));
  }
}

/**
 * Decode a `DisputeResolution` enum value. Handles the `[u32, Symbol, ...]`
 * shape, a plain variant string, or an object keyed by the variant name.
 */
function mapDisputeResolution(v: Native): DisputeResolution {
  if (v && typeof v === 'object' && !Array.isArray(v) && !(v instanceof Map)) {
    if ('Split' in v) {
      return { type: 'Split', percentage: toNum((v as Native).Split) };
    }
    if ('Agent' in v) return { type: 'Agent' };
    if ('Client' in v) return { type: 'Client' };
  }
  if (v instanceof Map) {
    const m = v as Map<Native, Native>;
    if (m.has('Split')) return { type: 'Split', percentage: toNum(m.get('Split')) };
    if (m.has('Agent')) return { type: 'Agent' };
    if (m.has('Client')) return { type: 'Client' };
  }
  if (Array.isArray(v)) {
    const name = enumVal(v);
    if (name === 'Split') {
      const payload = v.find((el) => typeof el === 'number' || typeof el === 'bigint');
      return { type: 'Split', percentage: toNum(payload) };
    }
    if (name === 'Agent') return { type: 'Agent' };
    if (name === 'Client') return { type: 'Client' };
  }
  if (typeof v === 'string') {
    if (v === 'Agent') return { type: 'Agent' };
    if (v === 'Client') return { type: 'Client' };
  }
  throw new Error(contractErrorMessage('InvalidResolution'));
}

function mapPaymentRecord(raw: Native): PaymentRecord {
  return {
    jobId: toNum(raw.job_id),
    account: toStr(raw.account),
    amount: toNum(raw.amount),
    fee: toNum(raw.fee),
    token: toStr(raw.token),
    txHash: optionVal<string>(raw.tx_hash, toHex),
    createdAt: toNum(raw.created_at),
  };
}

function mapDisputeEvidence(raw: Native): DisputeEvidence {
  return {
    id: toNum(raw.id),
    disputeId: toNum(raw.dispute_id),
    jobId: toNum(raw.job_id),
    submitter: toStr(raw.submitter),
    uri: toStr(raw.uri),
    description: toStr(raw.description),
    submittedAt: toNum(raw.submitted_at),
  };
}

function mapDispute(raw: Native): Dispute {
  const evidenceRaw = raw.evidence ?? raw.evidence_list ?? [];
  const evidence = Array.isArray(evidenceRaw)
    ? (evidenceRaw as Native[]).map(mapDisputeEvidence)
    : [];
  const resolutionRaw = raw.resolution;
  const resolution =
    resolutionRaw === null || resolutionRaw === undefined
      ? null
      : optionVal<DisputeResolution>(resolutionRaw, mapDisputeResolution);
  return {
    id: toNum(raw.id),
    jobId: toNum(raw.job_id),
    raisedBy: toStr(raw.raised_by),
    reason: toStr(raw.reason),
    evidenceUri: toStr(raw.evidence_uri),
    evidence,
    status: (enumVal(raw.status) as Dispute['status']) || 'Open',
    resolver: optionVal<string>(raw.resolver, toStr),
    resolution,
    rationale: optionVal<string>(raw.rationale, toStr),
    fee: toNum(raw.fee),
    createdAt: toNum(raw.created_at),
    resolvedAt: optionVal<number>(raw.resolved_at, toNum),
  };
}

function mapPlatformConfig(raw: Native): PlatformConfig {
  return {
    admin: toStr(raw.admin),
    feeBps: toNum(raw.fee_bps ?? raw.platform_fee_bps),
    disputeFee: toNum(raw.dispute_fee),
    disputeWindowDays: toNum(raw.dispute_window_days),
    minReputation: toNum(raw.min_reputation),
    paused: toBool(raw.paused),
    token: toStr(raw.token),
  };
}

function mapAttestation(raw: Native): Attestation {
  return {
    id: toNum(raw.id),
    verifier: toStr(raw.verifier),
    agent: toStr(raw.agent),
    skill: toStr(raw.skill),
    evidenceUri: toStr(raw.evidence_uri),
    issuedAt: toNum(raw.issued_at),
    expiresAt: optionVal<number>(raw.expires_at, toNum),
    revoked: toBool(raw.revoked),
  };
}

// ── contract event decoding ───────────────────────────────────────────────────
/** Map a contract event name (snake_case or PascalCase) to a notification type. */
function normalizeEventType(name: string): MarketplaceEventType | null {
  const key = name.replace(/[^a-zA-Z]/g, '').toLowerCase();
  switch (key) {
    case 'bidplaced':
    case 'bidplacedevent':
      return 'BidPlaced';
    case 'bidaccepted':
    case 'bidacceptedevent':
      return 'BidAccepted';
    case 'deliverablesubmitted':
    case 'deliverablesubmittedevent':
      return 'DeliverableSubmitted';
    case 'disputeraised':
    case 'disputeraisedevent':
      return 'DisputeRaised';
    default:
      return null;
  }
}

/** Decode a single ScVal topic/value into a native JS value, tolerating failures. */
function decodeScValSafe(v: unknown): Native {
  if (v === null || v === undefined) return null;
  try {
    if (v instanceof xdr.ScVal) return scValToNative(v);
  } catch {
    // fall through
  }
  return v;
}

/** Extract the event name from the first topic (Symbol/String). */
function eventNameFromTopics(topics: unknown[]): string {
  for (const t of topics) {
    const decoded = decodeScValSafe(t);
    if (typeof decoded === 'string' && decoded.length > 0) return decoded;
    if (Array.isArray(decoded)) {
      const s = enumVal(decoded);
      if (s) return s;
    }
  }
  return '';
}

/** Extract an address-like string from a decoded value. */
function asAddress(v: Native): string | null {
  if (typeof v === 'string' && v.length > 0) return v;
  if (v && typeof v === 'object' && !Array.isArray(v)) {
    const maybe = (v as Native).address ?? (v as Native).account;
    if (typeof maybe === 'string') return maybe;
  }
  return null;
}

/**
 * Decode a raw RPC contract event into a typed `MarketplaceEvent` when it is
 * one of the notification-relevant event kinds. Returns `null` otherwise.
 */
function decodeMarketplaceEvent(
  raw: RawContractEvent,
  address: string,
): MarketplaceEvent | null {
  const topics = Array.isArray(raw.topic) ? raw.topic : [];
  const name = eventNameFromTopics(topics);
  const type = normalizeEventType(name);
  if (!type) return null;

  const decodedTopics = topics.map(decodeScValSafe);
  const value = decodeScValSafe(raw.value);

  // Collect candidate ids/addresses from both topics and the event payload.
  const candidates: Native[] = [...decodedTopics.slice(1)];
  if (Array.isArray(value)) candidates.push(...value);
  else if (value && typeof value === 'object') {
    candidates.push(...Object.values(value as Record<string, Native>));
  } else if (value !== null && value !== undefined) {
    candidates.push(value);
  }

  let jobId: number | null = null;
  let disputeId: number | null = null;
  let actor: string | null = null;

  // Prefer explicitly named fields when the payload is a struct.
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    const obj = value as Record<string, Native>;
    if (obj.job_id !== undefined) jobId = toNum(obj.job_id);
    if (obj.dispute_id !== undefined) disputeId = toNum(obj.dispute_id);
    actor = asAddress(obj.agent) ?? asAddress(obj.client) ?? asAddress(obj.submitter) ?? null;
  }

  for (const c of candidates) {
    const a = asAddress(c);
    if (a && !actor) actor = a;
    if (jobId === null && (typeof c === 'number' || typeof c === 'bigint')) {
      jobId = toNum(c);
    }
  }

  // Dispute events carry a dispute id; fall back to the job id when absent.
  if (type === 'DisputeRaised' && disputeId === null && jobId !== null) {
    disputeId = jobId;
  }

  const id =
    raw.id ??
    raw.pagingToken ??
    `${raw.ledger ?? 0}:${name}:${jobId ?? disputeId ?? 0}:${raw.ledgerClosedAt ?? ''}`;

  return {
    id: String(id),
    type,
    ledger: toNum(raw.ledger),
    timestamp: raw.ledgerClosedAt ?? '',
    jobId,
    disputeId,
    actor,
    address,
    contractEvent: name,
  };
}
/* eslint-enable @typescript-eslint/no-explicit-any */

// ── amount formatting ─────────────────────────────────────────────────────────
/**
 * Format an i128 token amount (raw base units) into a decimal string using the
 * token's `decimals` (e.g. 7 for Stellar assets). Returns a plain decimal
 * string without thousands separators so it can be written straight to CSV.
 */
export function formatTokenAmount(
  amount: number | bigint | string,
  decimals: number,
): string {
  const raw = BigInt(amount);
  const negative = raw < 0n;
  const abs = negative ? -raw : raw;
  const d = Math.max(0, Math.trunc(decimals));
  if (d === 0) return `${negative ? '-' : ''}${abs.toString()}`;
  const base = 10n ** BigInt(d);
  const whole = abs / base;
  const frac = (abs % base).toString().padStart(d, '0').replace(/0+$/, '');
  const body = frac.length > 0 ? `${whole.toString()}.${frac}` : whole.toString();
  return `${negative ? '-' : ''}${body}`;
}

// ── client ─────────────────────────────────────────────────────────────────────
export interface MarketplaceConfig {
  minJobBudget: number;
  maxJobBudget: number;
}

export class MarketplaceClient {
  constructor(
    private invokeContract: InvokeFn,
    private sendTx?: SendFn,
    private fetchEvents?: FetchEventsFn,
    private contractId?: string,
  ) {}

  /** Invoke a read method and return its `scValToNative` result. */
  private async call(method: string, ...args: xdr.ScVal[]): Promise<Native> {
    const raw = await this.invokeContract(method, ...args);
    if (raw === null || raw === undefined) return null;
    return scValToNative(raw);
  }

  /** Sign and submit a mutating call, returning its `scValToNative` result. */
  private async send(
    method: string,
    publicKey: string,
    signTransaction: SignFn,
    ...args: xdr.ScVal[]
  ): Promise<Native> {
    if (!this.sendTx) throw new Error('Write transactions are not available.');
    const raw = await this.sendTx(method, args, publicKey, signTransaction);
    if (raw === null || raw === undefined) return null;
    return scValToNative(raw);
  }

  // ── mutations (real signed Soroban transactions) ──────────────────────────
  async registerAgent(
    publicKey: string,
    signTransaction: SignFn,
    params: { name: string; description: string; skills: string[]; pricePerTask: number | bigint; metadataUri: string },
  ): Promise<number> {
    const raw = await this.send(
      'register_agent', publicKey, signTransaction,
      addr(publicKey),
      str(params.name),
      str(params.description),
      strVec(params.skills),
      i128(params.pricePerTask),
      str(params.metadataUri),
    );
    return toNum(unwrapResult(raw));
  }

  async postJob(
    publicKey: string,
    signTransaction: SignFn,
    params: { title: string; description: string; category: string; requiredSkills: string[]; budget: number | bigint; deadlineDays: number },
  ): Promise<number> {
    const raw = await this.send(
      'post_job_with_category', publicKey, signTransaction,
      addr(publicKey),
      str(params.title),
      str(params.description),
      str(params.category),
      strVec(params.requiredSkills),
      i128(params.budget),
      u64(params.deadlineDays),
      nativeToScVal([], { type: 'vec<address>' }),
      u32(0),
    );
    return toNum(unwrapResult(raw));
  }

  async placeBid(
    publicKey: string,
    signTransaction: SignFn,
    params: { jobId: number; amount: number | bigint; proposedTimelineDays: number; proposal: string },
  ): Promise<number> {
    const raw = await this.send(
      'place_bid', publicKey, signTransaction,
      addr(publicKey),
      u64(params.jobId),
      i128(params.amount),
      u64(params.proposedTimelineDays),
      str(params.proposal),
    );
    return toNum(unwrapResult(raw));
  }

  async acceptBid(publicKey: string, signTransaction: SignFn, jobId: number, bidId: number): Promise<void> {
    const raw = await this.send(
      'accept_bid', publicKey, signTransaction, addr(publicKey), u64(jobId), u64(bidId),
    );
    unwrapResult(raw);
  }

  async submitDeliverable(
    publicKey: string,
    signTransaction: SignFn,
    jobId: number,
    deliverableHash: Uint8Array,
  ): Promise<void> {
    const raw = await this.send(
      'submit_deliverable', publicKey, signTransaction,
      addr(publicKey), u64(jobId), bytes32(deliverableHash),
    );
    unwrapResult(raw);
  }

  async approveDeliverable(publicKey: string, signTransaction: SignFn, jobId: number): Promise<void> {
    const raw = await this.send(
      'approve_deliverable', publicKey, signTransaction, addr(publicKey), u64(jobId),
    );
    unwrapResult(raw);
  }

  async reclaimExpiredEscrow(publicKey: string, signTransaction: SignFn, jobId: number): Promise<void> {
    const raw = await this.send(
      'reclaim_expired_escrow', publicKey, signTransaction, addr(publicKey), u64(jobId),
    );
    unwrapResult(raw);
  }

  async cancelJob(publicKey: string, signTransaction: SignFn, jobId: number): Promise<void> {
    const raw = await this.send(
      'cancel_job', publicKey, signTransaction, addr(publicKey), u64(jobId),
    );
    unwrapResult(raw);
  }

  async addCategory(
    publicKey: string,
    signTransaction: SignFn,
    category: string,
  ): Promise<void> {
    const raw = await this.send(
      'add_category', publicKey, signTransaction, addr(publicKey), str(category),
    );
    unwrapResult(raw);
  }

  async removeCategory(
    publicKey: string,
    signTransaction: SignFn,
    category: string,
  ): Promise<void> {
    const raw = await this.send(
      'remove_category', publicKey, signTransaction, addr(publicKey), str(category),
    );
    unwrapResult(raw);
  }

  async withdrawBid(
    publicKey: string,
    signTransaction: SignFn,
    jobId: number,
    bidId: number,
  ): Promise<void> {
    const raw = await this.send(
      'withdraw_bid', publicKey, signTransaction,
      addr(publicKey), u64(jobId), u64(bidId),
    );
    unwrapResult(raw);
  }

  async raiseDispute(
    publicKey: string,
    signTransaction: SignFn,
    jobId: number,
    reason: string,
    evidenceUri: string,
  ): Promise<number> {
    const raw = await this.send(
      'raise_dispute', publicKey, signTransaction,
      addr(publicKey), u64(jobId), str(reason), str(evidenceUri),
    );
    return toNum(unwrapResult(raw));
  }

  async leaveReview(
    publicKey: string,
    signTransaction: SignFn,
    jobId: number,
    rating: number,
    comment: string,
  ): Promise<void> {
    if (!Number.isInteger(rating) || rating < 1 || rating > 5) {
      throw new Error(contractErrorMessage('InvalidRating'));
    }
    const raw = await this.send(
      'leave_review', publicKey, signTransaction,
      addr(publicKey), u64(jobId), u32(rating), str(comment),
    );
    unwrapResult(raw);
  }

  async resolveDispute(
    publicKey: string,
    signTransaction: SignFn,
    jobId: number,
    resolution: DisputeResolution,
    rationale = '',
  ): Promise<void> {
    const raw = await this.send(
      'resolve_dispute', publicKey, signTransaction,
      addr(publicKey), u64(jobId), encodeDisputeResolution(resolution), str(rationale),
    );
    unwrapResult(raw);
  }

  // ── disputes ───────────────────────────────────────────────────────────────
  /** Fetch a dispute by its id. */
  async getDispute(disputeId: number): Promise<Dispute> {
    return mapDispute(unwrapResult(await this.call('get_dispute', u64(disputeId))));
  }

  /** Fetch the dispute attached to a job, if any. */
  async getDisputeByJob(jobId: number): Promise<Dispute | null> {
    const opt = optionVal(await this.call('get_dispute_by_job', u64(jobId)), (x) => x);
    return opt ? mapDispute(opt) : null;
  }

  /** Fetch the evidence list for a dispute. */
  async getDisputeEvidence(disputeId: number): Promise<DisputeEvidence[]> {
    const v = await this.call('get_dispute_evidence', u64(disputeId));
    return Array.isArray(v) ? (v as Native[]).map(mapDisputeEvidence) : [];
  }

  /**
   * Submit additional evidence for an open dispute. Returns the new evidence
   * id, or `null` when the deployed contract does not expose this entrypoint
   * (use `supportsDisputeEvidenceSubmission` to hide the form).
   */
  async submitDisputeEvidence(
    publicKey: string,
    signTransaction: SignFn,
    disputeId: number,
    uri: string,
    description = '',
  ): Promise<number | null> {
    if (!(await this.supportsDisputeEvidenceSubmission())) return null;
    const raw = await this.send(
      'submit_dispute_evidence', publicKey, signTransaction,
      addr(publicKey), u64(disputeId), str(uri), str(description),
    );
    return toNum(unwrapResult(raw));
  }

  /** True when the deployed contract supports `submit_dispute_evidence`. */
  async supportsDisputeEvidenceSubmission(): Promise<boolean> {
    try {
      await this.call('get_dispute_evidence', u64(0));
      return true;
    } catch {
      return false;
    }
  }

  /** Fee (in token base units) charged to raise a dispute. */
  async getDisputeFee(): Promise<number> {
    return toNum(await this.call('get_dispute_fee'));
  }

  /** Dispute ids assigned to a resolver. */
  async getDisputesByResolver(
    resolver: string,
    offset: number,
    limit: number,
  ): Promise<number[]> {
    return toIdArray(
      await this.call('get_disputes_by_resolver', addr(resolver), u64(offset), u64(limit)),
    );
  }

  // ── admin: pause / config / roles ──────────────────────────────────────────
  /** On-chain admin address. */
  async getAdmin(): Promise<string> {
    return toStr(await this.call('get_admin'));
  }

  /** Current platform configuration. */
  async getConfig(): Promise<PlatformConfig> {
    return mapPlatformConfig(await this.call('get_config'));
  }

  /** True when the contract is paused. */
  async getPauseState(): Promise<boolean> {
    return toBool(await this.call('get_pause_state'));
  }

  /** Admin-only: pause the contract. */
  async pause(publicKey: string, signTransaction: SignFn): Promise<void> {
    unwrapResult(await this.send('pause', publicKey, signTransaction, addr(publicKey)));
  }

  /** Admin-only: unpause the contract. */
  async unpause(publicKey: string, signTransaction: SignFn): Promise<void> {
    unwrapResult(await this.send('unpause', publicKey, signTransaction, addr(publicKey)));
  }

  /** Admin-only: update platform configuration. */
  async updateConfig(
    publicKey: string,
    signTransaction: SignFn,
    config: Partial<PlatformConfig>,
  ): Promise<void> {
    const raw = await this.send(
      'update_config', publicKey, signTransaction,
      addr(publicKey),
      u32(config.feeBps ?? 0),
      i128(config.disputeFee ?? 0),
      u64(config.disputeWindowDays ?? 0),
      u32(config.minReputation ?? 0),
    );
    unwrapResult(raw);
  }

  /** Admin-only: authorize a skill verifier. */
  async addVerifier(publicKey: string, signTransaction: SignFn, verifier: string): Promise<void> {
    unwrapResult(
      await this.send('add_verifier', publicKey, signTransaction, addr(publicKey), addr(verifier)),
    );
  }

  /** Admin-only: revoke a skill verifier. */
  async removeVerifier(publicKey: string, signTransaction: SignFn, verifier: string): Promise<void> {
    unwrapResult(
      await this.send('remove_verifier', publicKey, signTransaction, addr(publicKey), addr(verifier)),
    );
  }

  /** List of authorized skill verifiers. */
  async getVerifiers(): Promise<string[]> {
    return toStringArray(await this.call('get_verifiers'));
  }

  /** Admin-only: authorize a dispute resolver. */
  async addResolver(publicKey: string, signTransaction: SignFn, resolver: string): Promise<void> {
    unwrapResult(
      await this.send('add_resolver', publicKey, signTransaction, addr(publicKey), addr(resolver)),
    );
  }

  /** Admin-only: revoke a dispute resolver. */
  async removeResolver(publicKey: string, signTransaction: SignFn, resolver: string): Promise<void> {
    unwrapResult(
      await this.send('remove_resolver', publicKey, signTransaction, addr(publicKey), addr(resolver)),
    );
  }

  /** List of authorized dispute resolvers. */
  async getResolvers(): Promise<string[]> {
    return toStringArray(await this.call('get_resolvers'));
  }

  /** True when `address` is an authorized dispute resolver. */
  async isResolver(address: string): Promise<boolean> {
    return toBool(await this.call('is_resolver', addr(address)));
  }

  /** True when `address` is an authorized skill verifier. */
  async isVerifier(address: string): Promise<boolean> {
    return toBool(await this.call('is_verifier', addr(address)));
  }

  // ── skill attestations ─────────────────────────────────────────────────────
  /** Verifier-only: attest that `agent` has `skill`, backed by `evidenceUri`. */
  async attestSkill(
    publicKey: string,
    signTransaction: SignFn,
    params: { agent: string; skill: string; evidenceUri: string; expiresAt?: number | null },
  ): Promise<number> {
    const raw = await this.send(
      'attest_skill', publicKey, signTransaction,
      addr(publicKey),
      addr(params.agent),
      str(params.skill),
      str(params.evidenceUri),
      params.expiresAt === null || params.expiresAt === undefined
        ? nativeToScVal(null, { type: 'option' })
        : nativeToScVal(BigInt(params.expiresAt), { type: 'u64' }),
    );
    return toNum(unwrapResult(raw));
  }

  /** Verifier-only: revoke an attestation. */
  async revokeSkill(
    publicKey: string,
    signTransaction: SignFn,
    attestationId: number,
  ): Promise<void> {
    unwrapResult(
      await this.send(
        'revoke_skill', publicKey, signTransaction, addr(publicKey), u64(attestationId),
      ),
    );
  }

  /** Attestations issued by a verifier. */
  async getAttestationsByVerifier(
    verifier: string,
    offset: number,
    limit: number,
  ): Promise<Attestation[]> {
    const v = await this.call(
      'get_attestations_by_verifier', addr(verifier), u64(offset), u64(limit),
    );
    return Array.isArray(v) ? (v as Native[]).map(mapAttestation) : [];
  }

  /** Attestations issued for an agent. */
  async getAttestationsForAgent(
    agent: string,
    offset: number,
    limit: number,
  ): Promise<Attestation[]> {
    const v = await this.call(
      'get_attestations_for_agent', addr(agent), u64(offset), u64(limit),
    );
    return Array.isArray(v) ? (v as Native[]).map(mapAttestation) : [];
  }

  // ── compliance: denylist (admin-managed, no redeploy) ─────────────────────
  /** Read the full denylist of blocked addresses. */
  async getDenylist(): Promise<string[]> {
    return toStringArray(await this.call('get_denylist'));
  }

  /** Returns true if `address` is on the on-chain denylist. */
  async isAddressBlocked(address: string): Promise<boolean> {
    return toBool(await this.call('is_address_blocked', addr(address)));
  }

  /** Admin-only: add `address` to the denylist. */
  async addToDenylist(
    publicKey: string,
    signTransaction: SignFn,
    address: string,
  ): Promise<void> {
    const raw = await this.send(
      'add_to_denylist', publicKey, signTransaction, addr(publicKey), addr(address),
    );
    unwrapResult(raw);
  }

  /** Admin-only: remove `address` from the denylist. */
  async removeFromDenylist(
    publicKey: string,
    signTransaction: SignFn,
    address: string,
  ): Promise<void> {
    const raw = await this.send(
      'remove_from_denylist', publicKey, signTransaction, addr(publicKey), addr(address),
    );
    unwrapResult(raw);
  }

  // ── single-record getters (Result<T, Error>) ──────────────────────────────
  async getConfig(): Promise<MarketplaceConfig> {
    const raw = unwrapResult(await this.call('get_config'));
    return {
      minJobBudget: toNum(raw.min_job_budget),
      maxJobBudget: toNum(raw.max_job_budget),
    };
  }

  async getAgent(agentId: number): Promise<Agent> {
    return mapAgent(unwrapResult(await this.call('get_agent', u64(agentId))));
  }

  async getJob(jobId: number): Promise<Job> {
    return mapJob(unwrapResult(await this.call('get_job', u64(jobId))));
  }

  async getBid(bidId: number): Promise<Bid> {
    return mapBid(unwrapResult(await this.call('get_bid', u64(bidId))));
  }

  async getReview(reviewId: number): Promise<Review> {
    return mapReview(unwrapResult(await this.call('get_review', u64(reviewId))));
  }

  // ── owner / job lookups (Option<T>) ────────────────────────────────────────
  async getAgentByOwner(owner: string): Promise<Agent | null> {
    const opt = optionVal(await this.call('get_agent_by_owner', addr(owner)), (x) => x);
    return opt ? mapAgent(opt) : null;
  }

  async getEscrowByJob(jobId: number): Promise<Escrow | null> {
    const opt = optionVal(await this.call('get_escrow_by_job', u64(jobId)), (x) => x);
    return opt ? mapEscrow(opt) : null;
  }

  // ── bulk listings (Vec<T>) ─────────────────────────────────────────────────
  async getAllAgents(offset: number, limit: number): Promise<Agent[]> {
    const v = await this.call('get_all_agents', u64(offset), u64(limit));
    return Array.isArray(v) ? (v as Native[]).map(mapAgent) : [];
  }

  async getAllJobs(offset: number, limit: number): Promise<Job[]> {
    const v = await this.call('get_all_jobs', u64(offset), u64(limit));
    return Array.isArray(v) ? (v as Native[]).map(mapJob) : [];
  }

  async getCategories(): Promise<Category[]> {
    const raw = await this.call('get_categories');
    if (!Array.isArray(raw)) return [];
    return (raw as Native[]).map((category) => ({ name: toStr(category.name) }));
  }

  // ── paginated id indexes (Vec<u64>) ────────────────────────────────────────
  // Each accepts `offset`/`limit` and forwards them as trailing u64 args so the
  // contract returns a bounded slice instead of the full stored Vec.
  async getJobsByClient(client: string, offset: number, limit: number): Promise<number[]> {
    return toIdArray(
      await this.call('get_jobs_by_client', addr(client), u64(offset), u64(limit)),
    );
  }

  async getJobsByAgent(agent: string, offset: number, limit: number): Promise<number[]> {
    return toIdArray(
      await this.call('get_jobs_by_agent', addr(agent), u64(offset), u64(limit)),
    );
  }

  async getJobsByCategory(category: string, offset: number, limit: number): Promise<number[]> {
    return toIdArray(
      await this.call('get_jobs_by_category', str(category), u64(offset), u64(limit)),
    );
  }

  async getBidsByJob(jobId: number, offset: number, limit: number): Promise<number[]> {
    return toIdArray(
      await this.call('get_bids_by_job', u64(jobId), u64(offset), u64(limit)),
    );
  }

  async getBidsByAgent(agent: string, offset: number, limit: number): Promise<number[]> {
    return toIdArray(
      await this.call('get_bids_by_agent', addr(agent), u64(offset), u64(limit)),
    );
  }

  async getReviewsByReviewee(reviewee: string, offset: number, limit: number): Promise<number[]> {
    return toIdArray(
      await this.call('get_reviews_by_reviewee', addr(reviewee), u64(offset), u64(limit)),
    );
  }

  async getReviewsByReviewer(reviewer: string, offset: number, limit: number): Promise<number[]> {
    return toIdArray(
      await this.call('get_reviews_by_reviewer', addr(reviewer), u64(offset), u64(limit)),
    );
  }

  async getAgentsBySkill(skill: string, offset: number, limit: number): Promise<number[]> {
    return toIdArray(await this.call('get_agents_by_skill', str(skill), u64(offset), u64(limit)));
  }

  // ── payments (for CSV export) ──────────────────────────────────────────────
  /**
   * Fetch payment records for an account (jobs, amounts, fees, tx hashes).
   * Falls back to deriving records from the account's jobs + escrows when the
   * contract does not expose a dedicated `get_payments_by_account` method.
   */
  async getPaymentsByAccount(
    account: string,
    offset: number,
    limit: number,
  ): Promise<PaymentRecord[]> {
    try {
      const v = await this.call(
        'get_payments_by_account', addr(account), u64(offset), u64(limit),
      );
      if (Array.isArray(v)) return (v as Native[]).map(mapPaymentRecord);
    } catch {
      // Method not available on this contract version; fall through.
    }
    return this.derivePaymentsFromJobs(account, offset, limit);
  }

  /** Build payment records from a client's jobs and their linked escrows. */
  private async derivePaymentsFromJobs(
    account: string,
    offset: number,
    limit: number,
  ): Promise<PaymentRecord[]> {
    const jobIds = await this.getJobsByClient(account, offset, limit);
    const records = await Promise.all(
      jobIds.map(async (jobId): Promise<PaymentRecord | null> => {
        const escrow = await this.getEscrowByJob(jobId);
        if (!escrow) return null;
        return {
          jobId,
          account,
          amount: escrow.amount,
          fee: 0,
          token: escrow.token,
          txHash: null,
          createdAt: escrow.createdAt,
        };
      }),
    );
    return records.filter((r): r is PaymentRecord => r !== null);
  }

  // ── stats ──────────────────────────────────────────────────────────────────
  async getPlatformStats(): Promise<PlatformStats> {
    return mapPlatformStats(await this.call('get_platform_stats'));
  }

  // ── contract events (notification centre) ──────────────────────────────────
  /**
   * Fetch and decode marketplace contract events relevant to `address`
   * (bid placed, bid accepted, deliverable submitted, dispute raised).
   *
   * Requires the client to be constructed with a `fetchEvents` implementation
   * (backed by Stellar RPC `getEvents`) and a `contractId`. Returns an empty
   * list when event fetching is unavailable.
   */
  async getEventsForAddress(
    address: string,
    options: { startLedger?: number; cursor?: string; limit?: number } = {},
  ): Promise<MarketplaceEvent[]> {
    if (!this.fetchEvents || !this.contractId) return [];
    const { events } = await this.fetchEvents({
      contractId: this.contractId,
      startLedger: options.startLedger,
      cursor: options.cursor,
      limit: options.limit ?? 100,
    });
    const out: MarketplaceEvent[] = [];
    for (const raw of events ?? []) {
      if (raw.inSuccessfulContractCall === false) continue;
      const decoded = decodeMarketplaceEvent(raw, address);
      if (!decoded) continue;
      // Keep events that mention the address as actor, or that relate to a job
      // the address is party to (the caller can further filter by ownership).
      if (decoded.actor && decoded.actor !== address) {
        // Still include when the address appears anywhere in the raw payload.
        const mentions = JSON.stringify(raw).includes(address);
        if (!mentions) continue;
      }
      out.push(decoded);
    }
    return out;
  }

  // ── leaderboard helpers ────────────────────────────────────────────────────
  /**
   * Fetch a page of agents for the leaderboard. Returns agents along with the
   * reputation / volume fields needed for sorting. Stops early when a page is
   * short, so callers can request a large `limit` in one shot.
   */
  async getLeaderboardAgents(
    offset = 0,
    limit = 50,
  ): Promise<Agent[]> {
    const page = await this.getAllAgents(offset, limit);
    return page.filter((a) => a.isActive || a.totalJobsCompleted > 0);
  }

  /** Fetch all agents up to `maxAgents` by paging through `getAllAgents`. */
  async getAllAgentsPaged(pageSize = 50, maxAgents = 500): Promise<Agent[]> {
    const out: Agent[] = [];
    let offset = 0;
    while (out.length < maxAgents) {
      const page = await this.getAllAgents(offset, pageSize);
      if (page.length === 0) break;
      out.push(...page);
      if (page.length < pageSize) break;
      offset += pageSize;
    }
    return out.slice(0, maxAgents);
  }

  // ── convenience: resolve ids -> full records ────────────────────────────────
  async getJobsByIds(ids: number[]): Promise<Job[]> {
    return Promise.all(ids.map((id) => this.getJob(id)));
  }

  async getBidsByIds(ids: number[]): Promise<Bid[]> {
    return Promise.all(ids.map((id) => this.getBid(id)));
  }

  async getReviewsByIds(ids: number[]): Promise<Review[]> {
    return Promise.all(ids.map((id) => this.getReview(id)));
  }

  /** Fetch the full review records written by `reviewer`. */
  async getReviewsWrittenBy(reviewer: string, offset: number, limit: number): Promise<Review[]> {
    const ids = await this.getReviewsByReviewer(reviewer, offset, limit);
    return this.getReviewsByIds(ids);
  }
}

/** Human-readable label for a JobStatus fallback (when decoding yields ""). */
export const JOB_STATUS_LABELS: Record<string, string> = {
  Open: 'Open',
  InProgress: 'In Progress',
  Completed: 'Completed',
  Disputed: 'Disputed',
  Cancelled: 'Cancelled',
  Refunded: 'Refunded',
};

/** Human-readable label for a DisputeStatus fallback. */
export const DISPUTE_STATUS_LABELS: Record<string, string> = {
  Open: 'Open',
  UnderReview: 'Under Review',
  Resolved: 'Resolved',
  Cancelled: 'Cancelled',
};
