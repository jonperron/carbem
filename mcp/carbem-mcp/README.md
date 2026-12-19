# carbem-mcp

An [MCP](https://modelcontextprotocol.io) server (stdio) for carbem. It lets an
AI agent query the carbon emissions of Azure, IBM Cloud, OCI and Scaleway accounts.

## Build

```bash
cd mcp/carbem-mcp
cargo build --release   # binary: target/release/carbem-mcp
```

### Docker

From the repository root (the server builds against the carbem crate in this repo):

```bash
docker build -t carbem-mcp .
docker run -i --rm -e AZURE_TOKEN=... carbem-mcp
```

## Glama

The repository is set up for hosting on [Glama](https://glama.ai): `glama.json`
and the `Dockerfile` are at the repository root. Glama runs the stdio server and
exposes it over Streamable HTTP. The server starts and lists its tools with no
environment variables set. To make real queries, set the credentials below in
the Glama deployment environment.

## Credentials

The server reads credentials from its environment. They are never passed as tool
arguments, so the model never sees them. Set only the variables for the
providers you use:

| Provider | Variables |
|----------|-----------|
| azure    | `AZURE_TOKEN` or `CARBEM_AZURE_ACCESS_TOKEN` |
| ibm      | `IBM_API_KEY` or `CARBEM_IBM_API_KEY` |
| oci      | `OCI_CLI_TENANCY`, `OCI_CLI_USER`, `OCI_CLI_FINGERPRINT`, `OCI_CLI_KEY_FILE`, `OCI_CLI_REGION` |
| scaleway | `SCW_SECRET_KEY` or `CARBEM_SCW_SECRET_KEY` |

## Register with Claude Code

```bash
claude mcp add carbem -e AZURE_TOKEN=... -- /path/to/carbem-mcp
```

Other clients (`mcpServers` JSON config):

```json
{
  "mcpServers": {
    "carbem": {
      "command": "/path/to/carbem-mcp",
      "env": { "AZURE_TOKEN": "..." }
    }
  }
}
```

## Tool

`get_emissions(provider, query)` returns a JSON array of emission records
(`emissions_kg_co2eq`, `region`, `service`, `time_period`, ...).

`query` is the same JSON payload as carbem's `get_emissions` FFI function
(see the root README). For example:

```json
{
  "provider": "azure",
  "query": {
    "start_date": "2024-01-01T00:00:00Z",
    "end_date": "2024-02-01T00:00:00Z",
    "regions": ["eastus"],
    "report_type": "MonthlySummaryReport",
    "subscription_list": ["<subscription-id>"]
  }
}
```

Errors (missing credentials, invalid query, provider API failure) are returned
as tool errors with the carbem message.
