# Apta mortgage StepAgent

This is Apta's deployable Cerebrum control-flow applet. It follows the official WADK
`step_agent` interface but uses mortgage-specific control states and pauses at human
underwriting authority.

The execution context is deliberately commitment-only. Never place borrower, property,
credit, income, asset, document, or free-form reviewer data in this applet's context.

Build the applet for WeilChain, validate the WIDL, and deploy it with the official
Weilliptic toolchain documented at `docs.weilliptic.ai`. Pass the resulting contract ID to
the Apta API as `WEILLIPTIC_STEP_AGENT_CONTRACT_ID`. A deployed Cerebrum FlowRegistry ID is
also required as `WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID`. The applet resolves
`apta_flow_registry_v2`, Apta's WIDL-compatible registry that replaces the reserved `:`
composite-key separator used by the current platform deployment with a validated safe key.
