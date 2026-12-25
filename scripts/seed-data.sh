#!/usr/bin/env bash
set -euo pipefail

# Data Seeding Script for AI Agent Marketplace
# Usage: ./scripts/seed-data.sh [testnet|futurenet|standalone] [seed-file]
#
# Idempotent: agents that already exist for an owner are skipped, so running
# this script multiple times is safe and exits 0.

NETWORK="${1:-testnet}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SEED_FILE="${2:-$SCRIPT_DIR/seed/agents.json}"

echo "🌱 Seeding data for network: $NETWORK..."

# Check prerequisites
if ! command -v stellar &> /dev/null; then
    echo "❌ Required command 'stellar' not found. Install the Stellar CLI first."
    exit 1
fi

if [ ! -f ".contract-id-$NETWORK" ]; then
    echo "❌ Contract ID file .contract-id-$NETWORK not found. Run ./scripts/init-contract.sh $NETWORK first."
    exit 1
fi

if [ ! -f "$SEED_FILE" ]; then
    echo "❌ Seed data file not found: $SEED_FILE"
    exit 1
fi

CONTRACT_ID=$(cat ".contract-id-$NETWORK")
echo "📍 Using Contract ID: $CONTRACT_ID"
echo "📄 Using seed file: $SEED_FILE"

# Detect a JSON parser: prefer jq, fall back to python3, then node.
JSON_PARSER=""
if command -v jq &> /dev/null; then
    JSON_PARSER="jq"
elif command -v python3 &> /dev/null; then
    JSON_PARSER="python3"
elif command -v node &> /dev/null; then
    JSON_PARSER="node"
else
    echo "❌ No JSON parser found. Install 'jq', 'python3', or 'node'."
    exit 1
fi
echo "🔧 Using JSON parser: $JSON_PARSER"

# Emit one agent per line as tab-separated fields:
#   owner_key \t name \t description \t skills_json \t price_per_task \t metadata_uri
parse_agents() {
    local file="$1"
    case "$JSON_PARSER" in
        jq)
            jq -r '
              (if type == "array" then . else .agents end)[]
              | [
                  (.owner // "deployer"),
                  (.name // ""),
                  (.description // ""),
                  ((.skills // []) | tojson),
                  ((.price_per_task // 0) | tostring),
                  (.metadata_uri // "")
                ]
              | @tsv
            ' "$file"
            ;;
        python3)
            python3 - "$file" <<'PY'
import json, sys
with open(sys.argv[1], "r", encoding="utf-8") as fh:
    data = json.load(fh)
agents = data if isinstance(data, list) else data.get("agents", [])
for a in agents:
    fields = [
        str(a.get("owner", "deployer")),
        str(a.get("name", "")),
        str(a.get("description", "")),
        json.dumps(a.get("skills", [])),
        str(a.get("price_per_task", 0)),
        str(a.get("metadata_uri", "")),
    ]
    print("\t".join(fields))
PY
            ;;
        node)
            node -e '
              const fs = require("fs");
              const data = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
              const agents = Array.isArray(data) ? data : (data.agents || []);
              for (const a of agents) {
                const fields = [
                  String(a.owner ?? "deployer"),
                  String(a.name ?? ""),
                  String(a.description ?? ""),
                  JSON.stringify(a.skills ?? []),
                  String(a.price_per_task ?? 0),
                  String(a.metadata_uri ?? ""),
                ];
                console.log(fields.join("\t"));
              }
            ' "$file"
            ;;
    esac
}

# Returns 0 if the owner already has an agent registered, 1 otherwise.
owner_has_agent() {
    local owner_address="$1"
    local output
    if output=$(stellar contract invoke \
        --id "$CONTRACT_ID" \
        --source-account deployer \
        --network "$NETWORK" \
        -- \
        get_agent_by_owner \
        --owner "$owner_address" 2>&1); then
        # A successful call means an agent exists for this owner.
        return 0
    fi
    # Treat "not found" style errors as "no agent yet"; anything else is
    # surfaced so genuine failures are not silently swallowed.
    if echo "$output" | grep -qiE "not.?found|no agent|does not exist|None"; then
        return 1
    fi
    echo "⚠️  get_agent_by_owner failed for $owner_address: $output" >&2
    return 1
}

echo "🤖 Registering sample agents..."

registered=0
skipped=0

while IFS=$'\t' read -r owner_key name description skills price_per_task metadata_uri; do
    [ -z "${name:-}" ] && continue

    owner_key="${owner_key:-deployer}"
    owner_address=$(stellar keys address "$owner_key")

    if owner_has_agent "$owner_address"; then
        echo "⏭️  Skipping '$name' — agent already exists for owner $owner_address"
        skipped=$((skipped + 1))
        continue
    fi

    echo "➕ Registering '$name' for owner $owner_address..."

    set +e
    invoke_output=$(stellar contract invoke \
        --id "$CONTRACT_ID" \
        --source-account "$owner_key" \
        --network "$NETWORK" \
        -- \
        register_agent \
        --owner "$owner_address" \
        --name "$name" \
        --description "$description" \
        --skills "$skills" \
        --price_per_task "$price_per_task" \
        --metadata_uri "$metadata_uri" 2>&1)
    invoke_status=$?
    set -e

    if [ "$invoke_status" -eq 0 ]; then
        echo "✅ Registered '$name'"
        registered=$((registered + 1))
    elif echo "$invoke_output" | grep -qiE "AgentAlreadyExists|already exists"; then
        echo "⏭️  Skipping '$name' — AgentAlreadyExists reported by contract"
        skipped=$((skipped + 1))
    else
        echo "❌ Failed to register '$name':" >&2
        echo "$invoke_output" >&2
        exit 1
    fi
done < <(parse_agents "$SEED_FILE")

echo "✅ Sample agent registration complete (registered: $registered, skipped: $skipped)."
echo "🎉 Seeding step completed!"