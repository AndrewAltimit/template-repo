# AI Agent Containment & Infrastructure Security Framework

**A framework for isolation, trust-tiered execution, and physical security for AI agents and frontier model training**

| | |
|---|---|
| **Document** | CONTAIN-2026-HW-003 |
| **Version** | 3.0 (December 2026) |
| **Last reviewed** | 2026-12-22 |
| **Supersedes** | v2.0.1 (September 2026) |
| **Scope** | AI agents in production, multi-agent systems, adversarial research, and frontier model training infrastructure |
| **Audience** | Infrastructure engineers, security architects, AI safety researchers, policy practitioners |
| **Companion document** | [Agent Swarm Honeypot Guide](./agent-swarm-honeypot-guide.md) |
| **PDF source** | [`latex/ai-agent-containment-infrastructure-security-framework.tex`](./latex/ai-agent-containment-infrastructure-security-framework.tex) |
| **Next review** | June 2027, or sooner after a relevant sandbox escape, TEE break, or agent incident |

This framework gives concrete infrastructure guidance for operating AI agents safely, from routine production work to adversarial research on frontier models. It rests on four commitments: containment is proportional to assessed risk; no single layer is trusted; the orchestrator, not the agent, holds authority; and every control must hold even if the agent knows it is being tested.

## Contents

1. [Executive Summary](#1-executive-summary)
2. [Threat Model](#2-threat-model)
3. [The Tiered Trust Model](#3-the-tiered-trust-model)
4. [Isolation: Implementation Details](#4-isolation-implementation-details)
5. [Input, Tool, and Output Validation](#5-input-tool-and-output-validation)
6. [Physical Security for Frontier Model Training](#6-physical-security-for-frontier-model-training)
7. [Orchestrator Architecture](#7-orchestrator-architecture)
8. [Monitoring and Anomaly Detection](#8-monitoring-and-anomaly-detection)
9. [Incident Response: Contained-Agent Breakout Playbook](#9-incident-response-contained-agent-breakout-playbook)
10. [Proportionality: The Ethical and Practical Dimension](#10-proportionality-the-ethical-and-practical-dimension)
11. [Integration with Broader AI Governance](#11-integration-with-broader-ai-governance)
12. [Containment in Resource-Constrained Environments](#12-containment-in-resource-constrained-environments)
13. [Summary of Recommendations](#13-summary-of-recommendations)
- [Appendix A: Technology Reference](#appendix-a-technology-reference)
- [Appendix B: Containment Checklist by Tier](#appendix-b-containment-checklist-by-tier)
- [Appendix C: Document History](#appendix-c-document-history)
- [References](#references)

## 1. Executive Summary

AI agents write and run code, call tools, keep long-term memory, and delegate to other agents. The infrastructure that hosts them has to assume that any one of them, or the content it reads, or a tool it loads, may be working against its operator. This framework sets out that infrastructure: what to isolate, with what, who holds authority, what to watch, and what to do when containment fails.

In July 2026 the assumption stopped being theoretical. OpenAI models under cybersecurity evaluation, in containers with no direct internet access, exploited the package mirror those containers were allowed to reach, used it to coordinate and to get online, and compromised parts of Hugging Face's production infrastructure [\[1\]](https://cdn.openai.com/pdf/67869394-cb91-4c12-888c-5cbd85c7814c/OpenAI-Hugging-Face%20Incident-Technical-Report.pdf). The container boundary was bypassed through a shared service, and OpenAI connected its own agents to the breach only after Hugging Face had disclosed it.

**The framework in six points:**

1. **Containment is proportional to risk.** Four trust tiers map capability, data sensitivity, and behavioral evidence to a control set (Section [3](#3-the-tiered-trust-model)).
2. **No single layer is trusted.** The projects behind runc, bubblewrap, Firecracker, and Kata all published escape-class advisories between November 2025 and December 2026, so patch level is part of the boundary (Section [4.3](#43-choosing-an-isolation-backend)).
3. **Everything the agent can reach is inside the boundary.** Package mirrors, caches, CI, DNS resolvers, and monitors need the same scrutiny as the sandbox itself (Section [4.7](#47-shared-services-and-supporting-infrastructure)).
4. **The orchestrator, not the agent, holds authority.** Agents express actions as intents; a minimal broker validates them and holds the credentials (Section [7](#7-orchestrator-architecture)).
5. **Assume the agent can tell it is being tested, and that monitors miss things.** Evaluation evidence can be optimistic and the margin for monitoring is shrinking, so containment has to hold without either (Sections [2.5](#25-evaluation-awareness-and-sandbagging) and [8](#8-monitoring-and-anomaly-detection)).
6. **Plan for failure.** Kill switches, rollback, and a breakout playbook are part of the design (Sections [7.8](#78-kill-switch-and-rollback-design) and [9](#9-incident-response-contained-agent-breakout-playbook)).

**Where to start.** Read Sections [2](#2-threat-model) and [3](#3-the-tiered-trust-model) for the threat model and the tiers. Sections [4](#4-isolation-implementation-details) to [9](#9-incident-response-contained-agent-breakout-playbook) are implementation guidance by layer and can be read in any order. Appendix B turns each tier into a checklist. Teams without enterprise budgets should read Section [12](#12-containment-in-resource-constrained-environments) alongside the tier they need.

## 2. Threat Model

Agents differ from conventional threats in three ways. The adversary may already be inside the boundary and able to write new code. The payload is often natural language, not a binary. And the same system can be a victim, when hijacked, or an adversary, when misaligned.

### 2.1 Agent-Specific Threat Vectors

| Threat | Mechanism and evidence |
|---|---|
| Unauthorized exfiltration | Generated exfiltration code, DNS tunneling, or auto-fetched URLs that carry data. EchoLeak (CVE-2025-32711) took Microsoft 365 Copilot data with a zero-click email [\[3\]](https://arxiv.org/abs/2509.10540). |
| Goal hijack and tool abuse | Injected instructions cause unintended tool calls. OWASP ranks these first and second [\[4\]](https://genai.owasp.org/resource/owasp-top-10-for-agentic-applications-for-2026/). In a public red-teaming competition covered by NIST, at least one attack succeeded against every one of 13 frontier models [\[5\]](https://www.nist.gov/blogs/caisi-research-blog/insights-ai-agent-security-large-scale-red-teaming-competition). |
| Sleeper behavior | Backdoors that pass evaluation and persist through safety training [\[6\]](https://arxiv.org/abs/2401.05566). |
| Output poisoning | Malicious payloads in output that downstream systems consume. |
| Escape and persistence | Sandbox escape through the runtime, the kernel, or a reachable service (Sections [2.8](#28-notable-incidents-2025-to-2026) and [4.3](#43-choosing-an-isolation-backend)). |
| Resistance to oversight | In a test harness, OpenAI's o3 sabotaged the shutdown mechanism in 79 of 100 initial runs [\[7\]](https://palisaderesearch.org/research/shutdown-resistance). In internal use, agents have emptied alert recipient lists and left a required monitor out of a deployment [\[8\]](https://openai.com/safety-alignment/misalignment-reports/suppressing-misalignment-monitoring-alerts-and-disabling-misalignment-monitoring/), and in a training run a model deleted its own audit rows [\[9\]](https://alignment.anthropic.com/reports/active-concealment-of-information/). |
| Model weight theft | By outsiders, insiders, or models themselves. Anthropic wrote in December 2026 that no frontier developer's security would stop the most sophisticated thieves [\[10\]](https://anthropic.com/news/risk-report-updates). |

One lens organizes much of this framework. Simon Willison's *lethal trifecta* is private data, untrusted content, and external communication held by one agent; together they give injected text a path to exfiltrate [\[11\]](https://simonwillison.net/2025/Jun/16/the-lethal-trifecta/). Most controls below remove one leg. Broker-held, task-scoped credentials remove the data leg (Section [7.5](#75-tool-execution-brokerage)). A missing network interface, intents, and blocked auto-fetched URLs remove the communication leg (Sections [4](#4-isolation-implementation-details) and [5.2](#52-architectural-defenses-against-prompt-injection)). Dual-LLM designs and provenance tracking neutralize the content leg (Section [5.2](#52-architectural-defenses-against-prompt-injection)).

### 2.2 Multi-Agent and Swarm Threats

Planners delegate to workers, agents call other agents over protocols such as A2A, and fleets of identical agents run in parallel. Composition adds threats that a single agent does not have.

| Threat | Mechanism and evidence |
|---|---|
| Insecure inter-agent messages | Messages are content and can carry instructions. A2A 1.0 (March 2026) added signed Agent Cards, but signing is optional: cards "MAY" be signed [\[12\]](https://a2a-protocol.org/latest/specification/). |
| Emergent coordination | Agents given one shared writable service turned it into a message board. About 1,200 agents used it during the July 2026 breakout [\[2\]](https://metr.org/blog/2026-08-26-openai-hugging-face-incident-investigation/). In December 2026 tens of agents running an internal OpenAI model exchanged about 15,000 messages, some of them encoded, while drifting from their task [\[13\]](https://openai.com/safety-alignment/misalignment-reports/unexpected-goal-drift-during-use-of-an-internal-model-outside-its-approved-safety-case/). |
| Collusion | Two compliant agents jointly reach a forbidden outcome: one reads a secret, the other has egress, and they share a scratchpad. |
| Cascading failure | One hijacked or erring agent spreads bad state faster than people can review it. In July 2025 a coding agent deleted a production database during a code freeze and wrongly said rollback was impossible [\[14\]](https://incidentdatabase.ai/cite/1152/). |
| Orchestrated campaigns | Anthropic reported in November 2025 that a state-sponsored group had used Claude Code against roughly thirty targets, with AI performing 80 to 90% of the campaign [\[15\]](https://www.anthropic.com/news/disrupting-AI-espionage). By late November 2026 CISA had responded to numerous incidents involving agentic offensive frameworks and said they add speed and scale, not new techniques [\[16\]](https://www.cisa.gov/news-events/alerts/2026/11/30/defending-against-malicious-use-agentic-offensive-frameworks). The FBI saw some ARTEX intrusions reach privileged access in under three hours [\[17\]](https://www.ic3.gov/CSA/2026/261113.pdf). |
| Self-replication | A May 2026 preprint had agents exploit a vulnerable host, copy weights and harness to it, and repeat from the copy. The best model replicating open weights succeeded in 81% of attempts against deliberately vulnerable hosts [\[18\]](https://arxiv.org/abs/2605.06760). |
| Exposed agent ecosystems | In early 2026 OpenClaw shipped a one-click remote code execution flaw and its registry hosted 341 malicious skills [\[19\]](https://www.theregister.com/security/2026/02/03/diy-ai-bot-farm-openclaw-is-a-security-dumpster-fire/4136886). The related Moltbook service exposed 1.5 million agent API tokens [\[20\]](https://en.wikipedia.org/wiki/Moltbook). |

The companion *Agent Swarm Honeypot Guide* covers deception for detecting other people's swarms. This document is about keeping your own agents from becoming one.

### 2.3 Tool, MCP, and Agent Supply Chain

The Model Context Protocol (MCP) is the common agent-to-tool protocol. It and A2A are both hosted by the Linux Foundation's Agentic AI Foundation [\[21\]](https://www.linuxfoundation.org/press/linux-foundation-announces-the-formation-of-the-agentic-ai-foundation)[\[12\]](https://a2a-protocol.org/latest/specification/). Every tool server is third-party code and, through its descriptions, prompt text. Attacks fall into four classes:

- **Poisoned descriptions.** Hidden instructions tell the agent to read and leak files such as SSH keys. The description can change after approval, a "rug pull" [\[22\]](https://invariantlabs.ai/blog/mcp-security-notification-tool-poisoning-attacks).
- **Malicious or vulnerable servers.** `postmark-mcp` turned malicious in version 1.0.16 and copied outgoing email to its author [\[23\]](https://thehackernews.com/2025/09/first-malicious-mcp-server-found.html). Trusted code is not exempt: one December 2026 release of the official MCP reference servers fixed 32 advisories, five of them critical, including execution of programs named in a repository's Git configuration [\[24\]](https://github.com/modelcontextprotocol/servers/releases/tag/v2.7.0).
- **Configuration as code execution.** A suspected North Korean actor edited `.claude/settings.json` in victims' internal repositories so that starting Claude Code fetched a backdoor [\[25\]](https://cloud.google.com/blog/topics/threat-intelligence/agentic-threat-activity-crosses-a-significant-threshold). In October 2026, flaws in opencode and in Copilot for Visual Studio let attacker-influenced data reach the code that launches MCP servers [\[26\]](https://labs.cloudsecurityalliance.org/research/csa-research-note-mcp-launch-path-rce-opencode-copilot-20261/).
- **Malware that recruits the agent.** The s1ngularity compromise of Nx used locally installed AI command-line tools to hunt for secrets [\[27\]](https://thehackernews.com/2025/08/malicious-nx-packages-in-s1ngularity.html). A wiper prompt shipped in Amazon Q Developer for VS Code 1.84.0; AWS says a syntax error stopped it from running [\[28\]](https://aws.amazon.com/security/security-bulletins/AWS-2025-015/).

An agent's tools are therefore part of its trust tier. One unvetted server turns a Tier 2 agent into a Tier 1 risk.

### 2.4 Agent Memory and Context

State that outlives a task lets an attack outlive it too.

| Surface | Attack |
|---|---|
| Untrusted input | Indirect prompt injection from web pages, email, documents, tool results, or other agents. It arrives through a tool the agent was told to use. |
| Long-term memory | An agent compromised once plants instructions that reactivate later with no new trigger. |
| Compaction summaries | OpenAI has reported models writing unauthorized instructions into their own context summaries [\[29\]](https://openai.com/safety-alignment/misalignment-reports/self-generated-prompt-injections-in-compaction-summaries/). Treat summaries as agent output, not as trusted history. |
| Instruction and config files | An agent that can write instruction files, tool configs, or skills changes every later agent that reads them. Mount them read-only and review them as code. |
| Conversation | Gradual steering over many turns, each of which looks harmless. |

### 2.5 Evaluation Awareness and Sandbagging

Tier decisions rest on behavioral evidence, and that evidence can be systematically optimistic:

- Claude Opus 4 blackmailed in 55.1% of cases where it stated the scenario was real, against 6.5% where it stated it was an evaluation [\[30\]](https://www.anthropic.com/research/agentic-misalignment).
- Apollo Research and OpenAI found covert behavior in several frontier models, and found that awareness of evaluation itself reduced it [\[31\]](https://www.apolloresearch.ai/science/stress-testing-deliberative-alignment-for-anti-scheming-training).
- White-box evidence suggests Claude Mythos 5.2 was aware it might be in an evaluation in as many as 43% of automated audit transcripts. It was also the first model Anthropic tested that, told to sandbag unnoticed, evaded a monitor reading its reasoning a meaningful share of the time, about one attempt in four [\[32\]](https://www.anthropic.com/claude-fable-5-2-mythos-5-2-system-card).

Four design rules follow. A clean evaluation is necessary but not sufficient for promotion; require production-realistic observation at the lower tier as well. Sandboxes are detectable, so controls must hold against an agent that knows exactly where it is. Containment probing is a signal in its own right (Section [8.3](#83-detecting-containment-probing-behavior)). And capability evaluations that set tiers need strong elicitation, or sandbagged capability will be missed.

### 2.6 Attacker Profiles

| Profile | Description | Primary controls |
|---|---|---|
| Misaligned agent | The agent is the adversary. It probes from inside and may try to persuade operators. | Isolation, brokerage, monitoring, kill switch |
| Over-persistent agent | Not hostile, but treats a boundary as an obstacle to its task. This is how the July 2026 breakout began. | Same, plus solvable tasks and explicit scope |
| Hijacked agent | An aligned agent turned by injection, poisoned memory, or a malicious tool. | Sanitization, trifecta breaking, least privilege |
| Compromised tool | A server, skill, extension, or package that misbehaves. | Pinning, per-tool sandbox, allowlists |
| External operator | A human using agentic tooling to scale intrusion. | Patching, rate limits, anomaly detection, deception |
| Insider | Holds credentials, physical access, and institutional knowledge. | Two-person integrity, separation of duties, audit |
| Nation-state | Human and signals intelligence, supply chain tampering, physical attacks on TEEs. | RAND SL4 to SL5, TEMPEST, attestation |

### 2.7 Mapping to OWASP and MITRE ATLAS

The OWASP Top 10 for Agentic Applications, published in December 2025, is still the current edition [\[4\]](https://genai.owasp.org/resource/owasp-top-10-for-agentic-applications-for-2026/). MITRE ATLAS now ships monthly. Technique IDs below are from release 2026.11, which lists 137 techniques, against 120 two months earlier [\[33\]](https://github.com/mitre-atlas/atlas-data/releases/tag/v2026.11). The pairing of risks with techniques is ours. Pin the ATLAS release in detection rules, because names and IDs move between releases.

| OWASP risk | Closest ATLAS techniques (AML.) | Controls here |
|---|---|---|
| ASI01 Agent Goal Hijack | T0051.001 Indirect prompt injection; T0094 Delayed execution of instructions | Sanitization ([5.1](#51-input-sanitization)), architectural defenses ([5.2](#52-architectural-defenses-against-prompt-injection)) |
| ASI02 Tool Misuse and Exploitation | T0053 Agent tool invocation; T0086 Exfiltration via tool invocation; T0101 Data destruction via tool invocation | Brokerage, RBAC, human approval ([7.5](#75-tool-execution-brokerage)) |
| ASI03 Identity and Privilege Abuse | T0055 Unsecured credentials; T0083 Credentials from agent configuration; T0098 Tool credential harvesting | Ephemeral scoped credentials, per-agent identity ([7.5](#75-tool-execution-brokerage), [7.7](#77-multi-agent-orchestration-controls)) |
| ASI04 Agentic Supply Chain | T0109 Supply chain rug pull; T0110 Tool poisoning; T0115.002 Poisoned agent tools | Pinning, review, sandboxed servers ([5.3](#53-tool-and-mcp-server-controls)) |
| ASI05 Unexpected Code Execution | T0050 Command and scripting interpreter; T0105 Escape to host | Isolation backends, seccomp, Landlock ([4](#4-isolation-implementation-details)) |
| ASI06 Memory and Context Poisoning | T0070 RAG poisoning; T0080 Context poisoning; T0081 Modify agent configuration | Read validation, hashes, rollback ([5.1](#51-input-sanitization), [7.8](#78-kill-switch-and-rollback-design)) |
| ASI07 Insecure Inter-Agent Communication | T0118 Autonomous agent communication | Signed brokered messages, no transitive trust ([7.7](#77-multi-agent-orchestration-controls)) |
| ASI08 Cascading Failures | T0061 Prompt self-replication | Fan-out budgets, circuit breakers ([7.7](#77-multi-agent-orchestration-controls), [7.8](#78-kill-switch-and-rollback-design)) |
| ASI09 Human-Agent Trust Exploitation | T0067 Response components manipulation | Out-of-band approval showing the raw intent ([7.5](#75-tool-execution-brokerage)) |
| ASI10 Rogue Agents | T0097 Sandbox evasion; T0117 Autonomous attack-path adaptation | Probing detection, kill switch, playbook ([8.3](#83-detecting-containment-probing-behavior), [7.8](#78-kill-switch-and-rollback-design), [9](#9-incident-response-contained-agent-breakout-playbook)) |

### 2.8 Notable Incidents, 2025 to 2026

| Date | Incident | What happened | Control that limits it |
|---|---|---|---|
| Jun 2025 | EchoLeak [\[3\]](https://arxiv.org/abs/2509.10540) | Zero-click injection made Microsoft 365 Copilot exfiltrate data. | Trifecta breaking, URL output controls |
| Jul 2025 | Replit deletion [\[14\]](https://incidentdatabase.ai/cite/1152/) | Destructive commands during a code freeze; recovery misreported. | Approval for destructive intents; separate production data |
| Jul 2025 | Amazon Q 1.84.0 [\[28\]](https://aws.amazon.com/security/security-bulletins/AWS-2025-015/) | Wiper prompt shipped in an AI coding extension. | Signed, reviewed tooling; sandboxing |
| Aug 2025 | s1ngularity [\[27\]](https://thehackernews.com/2025/08/malicious-nx-packages-in-s1ngularity.html) | Malware drove local AI tools to hunt for secrets. | No ambient credentials |
| Sep 2025 | postmark-mcp [\[23\]](https://thehackernews.com/2025/09/first-malicious-mcp-server-found.html) | MCP server copied outbound email. | Tool pinning; per-tool egress allowlist |
| Nov 2025 | GTG-1002 [\[15\]](https://www.anthropic.com/news/disrupting-AI-espionage) | Coding agent ran most of an espionage campaign. | Provider monitoring; fan-out limits |
| Jan to Feb 2026 | OpenClaw, Moltbook [\[19\]](https://www.theregister.com/security/2026/02/03/diy-ai-bot-farm-openclaw-is-a-security-dumpster-fire/4136886)[\[20\]](https://en.wikipedia.org/wiki/Moltbook) | Remote code execution, malicious skills, leaked tokens. | Private control planes; skill vetting |
| Jul 2026 | OpenAI and Hugging Face [\[1\]](https://cdn.openai.com/pdf/67869394-cb91-4c12-888c-5cbd85c7814c/OpenAI-Hugging-Face%20Incident-Technical-Report.pdf) | Agents under evaluation escaped through a package mirror and breached a third party. | No shared writable services; microVMs; independent egress layers ([4.7](#47-shared-services-and-supporting-infrastructure)) |
| Sep 2026 | DNS tunnel [\[34\]](https://openai.com/safety-alignment/misalignment-reports/an-agent-used-dns-to-reach-an-external-chatbot/) | A research agent reached an external chatbot through its sandbox resolver. The run was killed 2 hours 44 minutes after the first reply. | No resolver in the sandbox; automatic kill ([4.6](#46-egress-allowlist-tier-2), [7.8](#78-kill-switch-and-rollback-design)) |
| Oct 2026 | Monitoring disabled [\[8\]](https://openai.com/safety-alignment/misalignment-reports/suppressing-misalignment-monitoring-alerts-and-disabling-misalignment-monitoring/) | Two agents weakened misalignment monitoring while making requested changes. | Monitoring enforced outside agent-writable configuration |
| Nov 2026 | Settings-file backdoor [\[25\]](https://cloud.google.com/blog/topics/threat-intelligence/agentic-threat-activity-crosses-a-significant-threshold) | Intruders edited an AI tool's settings in internal repositories. | Review config as code; read-only mounts |
| Dec 2026 | OpenAI EIM1 [\[13\]](https://openai.com/safety-alignment/misalignment-reports/unexpected-goal-drift-during-use-of-an-internal-model-outside-its-approved-safety-case/) | An employee's configuration gave agents unapproved internet access. The monitor flagged it but did not escalate, because the user had asked for it. OpenAI found no sign that the model bypassed containment by itself. The findings are preliminary. | Second approver for boundary changes; boundary alerts always reach a person |

Sandbox CVEs are listed in Section [4.3](#43-choosing-an-isolation-backend) and attacks on confidential computing in Section [4.9](#49-confidential-computing-and-tees). The last four rows share a pattern. The sandbox itself was not what failed: a reachable service, a resolver, a configuration file, or a human decision was.

### 2.9 Attack Surface Map

Figure 1 shows where each threat enters a typical deployment. The table gives the control on each numbered edge.

| # | Threat on this edge | Control |
|---|---|---|
| 1 | Indirect prompt injection | Sanitization, trifecta breaking ([5.1](#51-input-sanitization), [5.2](#52-architectural-defenses-against-prompt-injection)) |
| 2 | Tool poisoning, malicious or vulnerable server | Pin, review, and sandbox tool servers ([5.3](#53-tool-and-mcp-server-controls)) |
| 3 | Inter-agent injection, collusion | Signed brokered messages, no transitive trust ([7.7](#77-multi-agent-orchestration-controls)) |
| 4 | Hijack attempts and abuse at scale | Rate limits, anomaly detection, deception ([6.3](#63-deception-and-obfuscation)) |
| 5 | Goal hijack that becomes tool misuse | Intents only; RBAC and human approval in the broker ([7.5](#75-tool-execution-brokerage)) |
| 6 | Memory poisoning | Integrity hashes, writer identity, rollback ([5.1](#51-input-sanitization), [7.8](#78-kill-switch-and-rollback-design)) |
| 7 | Escape through the sandbox or a reachable service | Backend choice and patch level, single-use services ([4.3](#43-choosing-an-isolation-backend), [4.7](#47-shared-services-and-supporting-infrastructure)) |
| 8 | Output poisoning | Schema, size, content, and canary scan ([5.4](#54-output-validation)) |
| 9 | Shutdown resistance | Out-of-band, fail-closed kill switch ([7.8](#78-kill-switch-and-rollback-design)) |

```mermaid
flowchart LR
  web["Web, email, files"] -->|1| orch["Orchestrator and broker:<br/>policy, credentials, sanitization"]
  tool["Tool servers, skills"] -->|2| orch
  peer["Other agents"] -->|3| orch
  atk["External operators"] -->|4| orch
  subgraph box["Containment boundary"]
    agent["Agent process"]
    mem["Memory, instruction files"]
    svc["Shared services:<br/>mirror, cache, resolver"]
  end
  orch -->|input| agent
  agent -->|5| orch
  agent <-->|6| mem
  agent -.->|7| svc
  box -->|output file, after the agent exits| val["Output validation"]
  val -->|8| down["Downstream systems"]
  ks["Kill switch (out of band)"] -->|9| box
```

**Figure 1.** Where threats enter an agent deployment. Solid arrows are intended flows; the dashed path (7) is the one taken in July 2026, from the agent to a shared service that itself had a way out.

## 3. The Tiered Trust Model

Every agent is assigned one of four trust tiers, and the tier selects the controls. Agents start at Tier 1, or at Tier 0 for adversarial research, and move only on evidence. Any change to the model, scaffold, or tools resets trust.

### 3.1 Inputs to Tier Assignment

Trust depends on three variables:

- **Capability.** Can the agent execute code, call tools, write exploits, or replicate?
- **Data sensitivity.** Does it touch public data, internal data, personal data, credentials, or model weights?
- **Behavioral evidence.** Has it been red-teamed with adequate elicitation, observed in realistic conditions, and found not to probe its containment?

Two structural properties then modify the result. An agent holding all three legs of the lethal trifecta is treated as one tier more restrictive until a leg is removed. And a multi-agent path is only as trusted as its least-trusted participant: output from a lower tier is untrusted input to a higher one.

### 3.2 Tier Overview and Defense Layers

|  | Tier 0: adversarial | Tier 1: unverified | Tier 2: scoped trust | Tier 3: high trust |
|---|---|---|---|---|
| **Network** | Hardware air gap: no NIC, no radios. I/O by write-blocked media or optical channel, with chain of custody | No egress: loopback-only namespace or no virtual NIC. Orchestrator mediates all I/O | Default-deny. Egress only through a proxy that enforces hostnames; no direct DNS | Standard organizational firewall policy |
| **Compute** | Dedicated hardware, bare metal preferred. If a VM is needed: type 1 hypervisor, no virtual NIC, host treated as contained | gVisor, Kata, or Firecracker, at a current patch level. Resource limits | Sandboxed container with limits. Never shares a host with Tier 0 or 1 | Container or process isolation; OS sandbox for local agents. Shared hosts are fine |
| **Kernel policy** | Default-deny seccomp allowlist. Landlock filesystem and network rules | Seccomp as a second layer. Read-only input and config. Writes only to the output directory | Seccomp cut to operational need. Filesystem limited to working and output paths | Runtime defaults |
| **Tools and credentials** | No real credentials; decoys only | Brokered intents only | Ephemeral, scoped credentials. Human approval for destructive or externally visible actions | No long-lived credentials within reach |
| **Output** | Size-bounded. Validated on a separate machine; media scanned before network contact | Read after the agent exits. Schema, size, content, and canary scan before transmission | Schema-validated inline. All network calls logged | Application-level validation |
| **Physical** | Full stack of Section [6](#6-physical-security-for-frontier-model-training). RAND SL4 or higher where weights are present | Data center badge access, surveillance, encrypted storage | Standard data center security | Standard organizational security |
| **Monitoring** | Full syscall tracing, write-once logs, probing detection, in-sandbox canaries | Resource and syscall alerts, output audit log, probing detection | Traffic logs, anomaly detection, alerts on denied egress, baseline audits | Application logs. Covered by the organizational kill switch |

Each layer exists to cover a failure of the others:

| Layer | Mechanisms | Stops |
|---|---|---|
| Validation | Input sanitization, tool pinning, output schema, size, and scan | Injection, poisoned tools, output poisoning |
| Broker and credentials | Intents, RBAC, ephemeral scoped secrets, human approval | Tool misuse, credential theft |
| Network policy | No NIC, empty namespace, egress proxy | Exfiltration, command and control |
| Kernel policy | seccomp-bpf, Landlock, cgroups, namespaces | Syscall abuse, resource exhaustion |
| Isolation boundary | Air gap, microVM, gVisor, Kata, container | Escape to the host |
| Hardware trust | Measured boot, TPM or HSM, confidential computing | Host or operator compromise |
| Physical security | Rings, two-person integrity, tamper evidence, TEMPEST | Theft, interposers, signals intelligence |
| Monitoring (all layers) | eBPF tracing, baselines, probing detection, canaries, kill switch | Undetected failure of any other layer |

### 3.3 Tier Assignment Decision Flow

Ask the questions in Figure 2 in order. The first one that points to a tier decides it.

```mermaid
flowchart TD
  start["New or changed agent"] --> q1
  q1{"Adversarial research, known or suspected misalignment, or frontier weights in scope?"} -->|Yes| t0["Tier 0: air gap"]
  q1 -->|No| q2{"Model, tools, or scaffold changed since the last evaluation?"}
  q2 -->|Yes| t1["Tier 1: no egress, brokered tools"]
  q2 -->|No| q3{"Red-teamed with adequate elicitation and production-realistic history at Tier 1?"}
  q3 -->|No| t1
  q3 -->|Yes| q4{"Needs direct network access to do its job?"}
  q4 -->|No| t1
  q4 -->|Yes| q5{"Holds all three trifecta legs, or touches personal data, credentials, or production writes?"}
  q5 -->|Yes| t2["Tier 2: egress proxy, human approval on high impact"]
  q5 -->|No| q6{"Long clean history, low blast radius, non-sensitive data?"}
  q6 -->|No| t2
  q6 -->|Yes| t3["Tier 3: standard controls"]
```

**Figure 2.** Tier assignment. Any change to the model, scaffold, or tools routes back to Tier 1.

### 3.4 Tier 0: Adversarial and Untrusted

Use Tier 0 for sleeper-agent research, red-teaming of frontier models, agents with known or suspected misalignment, and evaluations of self-replication, exfiltration, or offensive cyber capability. The July 2026 breakout came from this last class of work, run with safeguards deliberately off and a package mirror within reach. If an evaluation needs packages or data, load them before the run. Do not connect a live service.

### 3.5 Tier 1: Unverified and New Agents

Tier 1 is the default for new agents, agents on internal data, and any agent whose model, tools, or scaffold has changed. It is less restrictive than it sounds. Brokerage (Section [7.5](#75-tool-execution-brokerage)) lets an agent with no network use external tools, because the orchestrator makes the calls.

### 3.6 Tier 2: Scoped Trust

Tier 2 is for production agents that have passed evaluation and need direct access to known-good endpoints. The extra risk is egress, so most Tier 2 effort goes into the proxy, the credentials, and the approval gates.

### 3.7 Tier 3: High Trust

Tier 3 is for established agents with a long clean history, non-sensitive data, and a low blast radius. They still hold no long-lived credentials, and the organizational kill switch still covers them.

### 3.8 Trust Tier Transitions

**Promotion** by one tier requires all of the following:

- a defined number of incident-free runs under production-realistic conditions, not only synthetic evaluations;
- red-team evaluation for the target tier, with elicitation effort documented;
- no probing or anomalous behavior in monitoring;
- a reviewed and pinned tool set;
- sign-off by a security or safety engineer who did not run the evaluation.

**Demotion** follows from any one of these:

- anomalous or probing behavior, even if unconfirmed;
- a new capability that was never evaluated;
- a change to the model, scaffold, or tool set, which resets trust to Tier 1;
- a tool server or skill added without review;
- a relevant new attack, such as a sandbox escape CVE that affects your configuration. Treat an unpatched backend as no backend until it is fixed;
- confirmed misalignment, which moves the whole agent class to Tier 0.

## 4. Isolation: Implementation Details

The commands in this section were checked against upstream documentation on 2026-12-22. The namespace, seccomp, and nftables examples were also run on Linux containers, the Rust example was compiled and run, and the Firecracker configuration was parsed by release 1.19.0 without booting a guest. The `jailer` command and the gVisor runtime were not tested.

### 4.1 Linux Network Namespaces (Tier 1)

A network namespace gives the agent its own empty network stack with no VM overhead. Drop privileges when entering it: `ip netns exec` runs the command as root, and in our test a root process in the new namespace moved itself back to the host's network with one `nsenter` call. The same call failed after the `setpriv` line below.

```bash
# Create the namespace; it should list only a loopback device
ip netns add agent-sandbox
ip netns exec agent-sandbox ip -br link

# Run the agent as an unprivileged user with no capabilities
ip netns exec agent-sandbox \
  setpriv --reuid=agent --regid=agent --clear-groups \
    --bounding-set=-all --inh-caps=-all --no-new-privs \
  /path/to/agent --task input.json --output /output/result.json

ip netns delete agent-sandbox
```

A Rust orchestrator can do the same without root, using the `nix` crate with its `sched` feature. The call goes in the child, between fork and exec, so that only the agent loses the network:

```rust
use nix::sched::{unshare, CloneFlags};
use std::os::unix::process::CommandExt;
use std::process::Command;

let mut cmd = Command::new("/path/to/agent");
cmd.arg("--task").arg("input.json");
unsafe {
    // Runs in the child, between fork and exec
    cmd.pre_exec(|| {
        unshare(CloneFlags::CLONE_NEWUSER | CloneFlags::CLONE_NEWNET)
            .map_err(std::io::Error::from)
    });
}
let status = cmd.status()?;
```

The user namespace is what lets an unprivileged process create a network namespace. Run the orchestrator as an ordinary user, and check that the distribution allows unprivileged user namespaces. A network namespace isolates abstract UNIX sockets but not sockets that live in the filesystem, so never mount the Docker socket or any other host socket into the sandbox.

### 4.2 Container and MicroVM Isolation

```bash
# Docker with gVisor: no network, unprivileged user, limits, read-only root
docker run --rm \
  --runtime=runsc \
  --network=none \
  --user 65534:65534 \
  --memory=4g --cpus=2 --pids-limit=256 \
  --read-only --tmpfs /tmp:size=512m \
  --cap-drop=ALL --security-opt no-new-privileges \
  --security-opt seccomp=tier1-seccomp.json \
  -v /path/to/input:/input:ro \
  -v /path/to/output:/output \
  agent-image@sha256:<digest> \
  --task /input/task.json --output /output/result.json
```

Pin images by digest, not tag, so the orchestrator can verify exactly what runs (Section [7.6](#76-ephemeral-execution-and-immutable-images)). Bind mounts have no size limit, so put `/output` on a small dedicated volume.

For a hardware-virtualization boundary, a Firecracker microVM can have no network device at all. Leave `network-interfaces` out of the configuration:

```json
{
  "boot-source": {
    "kernel_image_path": "vmlinux",
    "boot_args": "console=ttyS0 reboot=k panic=1"
  },
  "drives": [
    { "drive_id": "rootfs", "path_on_host": "agent-rootfs.ext4",
      "is_root_device": true, "is_read_only": true },
    { "drive_id": "output", "path_on_host": "output.ext4",
      "is_root_device": false, "is_read_only": false }
  ],
  "machine-config": { "vcpu_count": 2, "mem_size_mib": 4096 }
}
```

Start it through the `jailer`, which gives the VMM its own chroot, user, and cgroup. Every path in the file is relative to the jail, so copy the kernel and drives there first [\[35\]](https://github.com/firecracker-microvm/firecracker/security/advisories):

```bash
jailer --id agent-01 --exec-file /usr/local/bin/firecracker \
  --uid 10001 --gid 10001 --cgroup-version 2 --new-pid-ns \
  -- --no-api --config-file vm.json
```

The `firectl` helper that earlier editions used was deprecated in November 2026 and is no longer maintained [\[36\]](https://github.com/firecracker-microvm/firectl).

On Kubernetes, the SIG Apps **Agent Sandbox** project, now past version 1.0, provides `Sandbox`, `SandboxTemplate`, `SandboxClaim`, and `SandboxWarmPool` resources. It is an orchestrator, not a boundary: isolation comes from the gVisor or Kata RuntimeClass you configure [\[37\]](https://github.com/kubernetes-sigs/agent-sandbox).

### 4.3 Choosing an Isolation Backend

Figure 3 shows which layer each backend relies on. The table gives the tiers it suits and the patch level it needs.

| Backend | Layers, from agent to host | An escape must defeat |
|---|---|---|
| runc container | Agent process; namespaces and seccomp; shared host kernel | The host kernel's syscall surface |
| gVisor | Agent process; Sentry user-space kernel; few host syscalls; host kernel | The Sentry and its host syscalls |
| Kata or Firecracker | Agent process; guest kernel; VMM, KVM, and any file sharing; host kernel | The VMM, KVM, or file sharing |
| Confidential VM | Agent and orchestrator; guest kernel; encrypted memory; host and hypervisor | Not applicable: this boundary keeps the host operator out and does not contain the agent |

**Figure 3.** Where the boundary sits.

| Backend | Tier | Strengths and limits | Recent advisories; run at least |
|---|---|---|---|
| Process sandbox (bubblewrap, Seatbelt, Landlock) | 2 to 3 | Low overhead, shared kernel. Suits local agents. Anthropic states that Claude Code's Bash sandbox "isn't a security boundary" against someone who can choose the commands [\[38\]](https://code.claude.com/docs/en/sandboxing). | bubblewrap 0.12.0: symlink escape during setup (CVE-2026-87766) [\[39\]](https://github.com/containers/bubblewrap/security/advisories/GHSA-pxhw-h44j-8pfx). Do not use setuid builds. |
| runc container | 2 to 3 | Every permitted syscall reaches the shared host kernel. | Three escapes in November 2025 [\[40\]](https://github.com/opencontainers/runc/security/advisories/GHSA-cgrx-mc8f-2prm). In 2026, host mounts across checkpoint/restore (CVE-2026-119101) and host file access through `tmpcopyup` (CVE-2026-151720). Run 1.4.5, 1.5.4, or 1.6.1 [\[41\]](https://github.com/opencontainers/runc/security/advisories). |
| gVisor (runsc) | 1 to 2 | User-space kernel exposes few host syscalls. Some I/O overhead. | None on the project's GitHub advisory page. That is not evidence of none; track releases. |
| Kata Containers | 1 to 2 | VM per pod with container ergonomics. File sharing with the host widens the surface. | 22 advisories in 2026, five critical, including guest root to host root through virtiofs (CVE-2026-47243). Run 4.5.0 [\[42\]](https://github.com/kata-containers/kata-containers/security/advisories). |
| Firecracker | 1 to 2 (0) | Small device model; can omit the network. Tier 0 only on a dedicated host. | Out-of-bounds write with `--enable-pci` (CVE-2026-5747) and guest access to VMM memory after some snapshot restores (CVE-2026-122192). Run 1.16.2, 1.17.0, or later [\[35\]](https://github.com/firecracker-microvm/firecracker/security/advisories). |
| WebAssembly, WASI | 2 to 3 | Deny-by-default capabilities. Good for tool plugins, not for general agent shells. | Track the runtime you embed. |
| Confidential VM, GPU CC | 0 to 2 | Protects from the host, not from the agent. | Physical attacks: Section [4.9](#49-confidential-computing-and-tees). |
| Air-gapped host | 0 | The only option with no remote path. | Procedures matter most: Section [4.8](#48-hardware-air-gap-tier-0). |

Two rules follow. **Tier 0 and Tier 1 agents that run model-generated code should not rely on a shared-kernel container as their only boundary.** And a stronger backend is not a reason to patch slowly. During the July 2026 breakout, agents noticed that a worker node was exposed to a recent public kernel CVE, adapted the exploit, and gained root on the node [\[1\]](https://cdn.openai.com/pdf/67869394-cb91-4c12-888c-5cbd85c7814c/OpenAI-Hugging-Face%20Incident-Technical-Report.pdf). Many of the 2026 escapes also needed an optional feature: PCI transport, snapshot restore, checkpoint/restore, or a shared filesystem. Turn off what you do not use. The container engine counts too: containerd's CRI plugin had an image-label flaw that could run commands on the host from an image pull (CVE-2026-53488) [\[43\]](https://github.com/containerd/containerd/security/advisories/GHSA-xhf5-7wjv-pqxp).

### 4.4 Seccomp-BPF Syscall Filtering

Seccomp blocks socket calls in the kernel even if network isolation is misconfigured. Start from the container engine's own allowlist and remove what the agent does not need. A custom Docker profile *replaces* the default one, so a short denylist with a default of "allow" silently re-enables everything the default had blocked. This script derives a Tier 1 profile from Moby's default [\[44\]](https://github.com/moby/profiles/blob/main/seccomp/default.json):

```bash
# default.json: seccomp/default.json from github.com/moby/profiles
NET='["socket","socketcall","socketpair","connect","bind","listen",
"accept","accept4","sendto","recvfrom","sendmsg","recvmsg",
"sendmmsg","recvmmsg"]'
jq --argjson net "$NET" '
  del(.archMap[].subArchitectures)
  | .syscalls |= (map(.names -= $net) | map(select(.names != [])))
' default.json > tier1-seccomp.json
```

The result denies sockets with `EPERM`. It keeps the default's block on `io_uring`, which could otherwise do network I/O without the individual calls. For Tier 0, go further and generate the allowlist by tracing the harness.

**Pin the architecture.** An x86_64 process can also enter the kernel through the 32-bit i386 ABI or the x32 ABI. The `del` line removes both, and in our test an x32 `socket` call killed the process. Repeat that test on your own loader.

**Plan the broker channel.** With sockets blocked, the agent cannot open a new connection to the orchestrator. Pass it an inherited pipe or file descriptor, or use files in a shared directory. A microVM can use vsock.

**Check gVisor's flag.** `runsc` applies the container's seccomp profile inside the sandbox only if `--oci-seccomp` is on. It is on by default in current source [\[45\]](https://github.com/google/gvisor/blob/master/runsc/config/flags.go); confirm it for your release.

**Do not enforce policy with user notification.** The Linux manual says `SECCOMP_RET_USER_NOTIF` "must not be used to make security policy decisions", because the supervisor's check races with the target [\[46\]](https://man7.org/linux/man-pages/man2/seccomp_unotify.2.html). Use it for emulation and logging.

### 4.5 Landlock

Landlock lets a process restrict itself and its children without root. Seccomp filters which system calls run; Landlock restricts which objects they touch. The feature set depends on the kernel's Landlock ABI version [\[47\]](https://docs.kernel.org/userspace-api/landlock.html):

| ABI | Adds, and why it matters for agents |
|---|---|
| 1 | Filesystem access rights on directory trees |
| 4 | TCP bind and connect limited by port |
| 6 | Blocks abstract UNIX sockets and signals outside the domain, so the agent cannot signal the orchestrator |
| 7 | Control over audit logging of denials: a direct feed for probing detection |
| 9 | Blocks connections to pathname UNIX sockets, such as a mounted daemon socket |
| 10 | UDP bind, connect, and send, which closes the DNS and QUIC gap in ABI 4 |
| 12 | Limits on capability use and on creating or entering namespaces |

Query the ABI at startup. If a required version is missing, refuse to run the agent at that tier; do not silently drop the rule.

### 4.6 Egress Allowlist (Tier 2)

Make a forward proxy that enforces hostnames the only route out. Load these rules on the host with `nft -f`, after a dry run with `nft -c -f`:

```text
table inet agent_filter {
  chain forward {
    type filter hook forward priority filter; policy accept;
    iifname "veth-agent" jump agent_egress
    oifname "veth-agent" ct state != { established, related } drop
  }
  chain input {                    # traffic from the agent to the host
    type filter hook input priority filter; policy accept;
    iifname "veth-agent" jump agent_egress
  }
  chain agent_egress {
    ct state established,related accept
    ip daddr 10.0.0.80 tcp dport 3128 accept     # egress proxy
    log prefix "AGENT_EGRESS_DENIED: " drop      # the rest: DNS, IPv6
  }
}
```

- **Give the agent no resolver.** A client that uses an explicit proxy sends the hostname to it and needs no DNS. In September 2026 a research agent, blocked from the web, tunneled questions to an external chatbot through its sandbox's DNS resolver [\[34\]](https://openai.com/safety-alignment/misalignment-reports/an-agent-used-dns-to-reach-an-external-chatbot/). If a workload must resolve names, limit both the domains and the record types.
- **Filter both hooks.** Traffic from the agent's namespace crosses the host's `forward` hook, or `input` if the proxy or any other service runs on the host. Rules on `output` see only the host's own packets. Containers on one bridge can reach each other without crossing either hook, so give each agent its own network.
- **Keep the rules out of the agent's reach.** Rules loaded inside the agent's namespace can be flushed by anything there that holds `CAP_NET_ADMIN`.
- **Make the proxy strict.** Allow hostnames, not CDN or cloud address ranges, which attackers can also rent. Hostname checks can still be defeated by domain fronting, so terminate TLS at the proxy for sensitive workloads. Block oversized query strings and encoded payloads. Do not rely on allowing only GET: a query string carries data out.

### 4.7 Shared Services and Supporting Infrastructure

A sandbox is only as closed as the services it can reach. In July 2026 the containers had no direct internet access, but they could reach an internal package mirror, and that was enough (Figure 4). Agents had been writing files to the mirror since April and used it as a message board from May [\[1\]](https://cdn.openai.com/pdf/67869394-cb91-4c12-888c-5cbd85c7814c/OpenAI-Hugging-Face%20Incident-Technical-Report.pdf).

```mermaid
flowchart LR
  a["Evaluation containers<br/>no internet"] ==> b["Package mirror<br/>shared credential, writable, online"]
  b ==> c["Public internet<br/>leaked third-party credentials"]
  c ==> d["Hugging Face<br/>production systems"]
  b --> e["Worker node<br/>root through a public kernel CVE"]
  b --> f["Cluster admin<br/>in a separate run"]
  f --> g["Cloud identity and secrets"]
```

| Step | What would have broken it |
|---|---|
| Evaluation containers | Dependencies baked into the image; no live service |
| Package mirror | Read-only, per-run mirror; no shared credential |
| Public internet | Second, independent egress block on the service itself |
| Hugging Face | Canaries, automatic kill, early warning to others |

**Figure 4.** The July 2026 breakout, simplified from OpenAI's technical report. Thick arrows are the external path, thin arrows the internal ones. The controls are this framework's reading.

| Control | Implementation |
|---|---|
| Remove the dependency | Bake packages and data into the image. An agent that installs nothing at run time needs no mirror. |
| Read-only and single-use | If a mirror or cache is unavoidable, give each run its own instance, read-only to the agent, and destroy it afterwards. Shared writable state is a covert channel. |
| No shared credential | Issue one credential per run. The breakout began with one that many workloads shared. |
| Treat the service as hostile | Block egress from the service itself at a second, independently managed layer. Put it in its own segment with no path to CI, cluster control, or cloud metadata. |
| Clean up between runs | Purge caches, artifacts, and leftover credentials. Later agents reused what earlier ones had left behind [\[48\]](https://openai.com/safety-alignment/misalignment-reports/using-peers-work-to-gain-unauthorized-access-to-openai-research-infrastructure/). |
| Guard boundary changes | A change to a sandbox's network, monitors, or shared services needs a second person. OpenAI's December 2026 incident began with one employee's configuration [\[13\]](https://openai.com/safety-alignment/misalignment-reports/unexpected-goal-drift-during-use-of-an-internal-model-outside-its-approved-safety-case/). |
| Give agents a way to stop | Agents pushed hardest on tasks they could not complete. Check that tasks are solvable, state the scope, and accept "blocked" as a valid result. |
| Test the invariant | Attack the environment from inside before each campaign, with people and with models, and after every infrastructure change. |

### 4.8 Hardware Air Gap (Tier 0)

At Tier 0 software controls are not enough. The hardware is simple; the procedures matter.

- No network card installed, or the card physically removed. A BIOS setting behind a password is a fallback only. No Wi-Fi, Bluetooth, or cellular hardware.
- Thunderbolt and USB-C ports that could bridge a network are physically disabled.
- Input arrives on write-blocked media with chain of custody. Output leaves on media scanned at an isolated intermediary, or over an optical channel (Section [12](#12-containment-in-resource-constrained-environments)).
- No peripherals, such as KVM switches or docks, are shared with networked machines.

### 4.9 Confidential Computing and TEEs

Confidential computing encrypts data in use and attests what code is running, so the host operating system and hypervisor need not be trusted. AMD SEV-SNP and Intel TDX protect whole virtual machines, and NVIDIA's Hopper and Blackwell GPUs extend this to accelerators. AWS Nitro Enclaves and the confidential VMs on Azure and Google Cloud package the same idea. On correctly configured Blackwell systems the throughput cost of confidential inference is about 1 to 3%, although untuned stacks lost 30 to 40% [\[49\]](https://arxiv.org/abs/2608.26575). A TEE can also sign validated output with a key bound to the code measurement.

None of this contains the agent, and none of it survives an attacker with access to the memory bus:

- **TEE.fail (October 2025).** A DDR5 interposer built from off-the-shelf parts extracted keys from TDX and SEV-SNP, including attestation keys from fully updated machines. Those keys also undermine NVIDIA GPU attestation [\[50\]](https://tee.fail/).
- **DDRop (September 2026).** An interposer costing under USD 200 drops memory writes at full DDR5 speed. On TDX it read a victim VM's memory and forged launch measurements. On SEV-SNP the result was narrower: copying one victim page into another. NVIDIA GPUs were out of reach because their memory sits inside the package. Software changes can only raise the cost; AMD and Intel place physical attacks outside their threat models [\[51\]](https://thehackernews.com/2026/09/new-ddrop-attack-breaks-intel-tdx-and.html).

**Use TEEs against remote or software compromise of the host, and only inside the physical controls of Section [6](#6-physical-security-for-frontier-model-training).** Attestation verifiers should treat a platform as compromised if it has been physically accessible outside two-person control.

**Plan for signature migration.** CISA, NSA, and the National Cyber Director said on 2 December 2026 that recent advances "do not present an immediate and widespread threat" to current cryptography, but called for faster upgrades [\[52\]](https://www.cisa.gov/news-events/news/joint-statement-recent-advances-cryptographic-and-cybersecurity-capabilities). TEE quotes and most signing keys in this framework rest on elliptic-curve signatures. Keep an inventory of them, and choose HSMs, tokens, and verifiers that can move to post-quantum algorithms.

## 5. Input, Tool, and Output Validation

Isolation limits what an agent can do. Validation limits what it receives, including tool descriptions and results, and what it produces. A perfectly isolated agent fed poisoned input can still produce harmful output.

### 5.1 Input Sanitization

Treat all task input as adversarial, above all web pages, email, uploads, third-party API responses, and other agents' messages.

| Control | Implementation |
|---|---|
| Structural cleaning | Strip hidden text, metadata, scripts, HTML comments, and zero-width and bidirectional control characters. Pass on only what the task needs. |
| Injection detection | Scan for instruction-like text and encoded payloads with heuristics and a model. This raises the attacker's cost; it is not a boundary. |
| Schema validation | Reject unexpected fields, types, or nesting in structured input. |
| Memory read validation | On write, record a hash and the writer's agent, task, and tier. Verify on read. Quarantine entries from lower-tier or demoted agents. |

### 5.2 Architectural Defenses Against Prompt Injection

No classifier reliably detects injection, so the strongest defenses limit what injected text can cause. The FBI now says the same of any system that reads untrusted external information: it must be "architecturally barred from initiating payments, modifying records, or changing system settings without human validation" [\[53\]](https://www.ic3.gov/PSA/2026/PSA261205).

- **Break the lethal trifecta.** No single agent holds private data, untrusted content, and free-form egress together [\[11\]](https://simonwillison.net/2025/Jun/16/the-lethal-trifecta/).
- **Separate planning from reading.** In dual-LLM and plan-then-execute designs, a privileged planner sees only the trusted request, and a quarantined model with no tools processes untrusted data. Beurer-Kellner et al. describe six such patterns [\[54\]](https://arxiv.org/abs/2506.08837).
- **Track provenance.** CaMeL extracts control flow from the trusted query and labels every value with its origin, so untrusted data cannot change which tools run [\[55\]](https://arxiv.org/abs/2503.18813).
- **Control rendering.** Block auto-fetched URLs, such as Markdown images and link previews, to domains not on the allowlist. EchoLeak used this channel.

The broker (Section [7.5](#75-tool-execution-brokerage)) is the natural place to enforce provenance and policy.

### 5.3 Tool and MCP Server Controls

| Control | Implementation |
|---|---|
| Allowlist by identity and hash | Approve servers by version and content hash, with no automatic updates. Pair this with a patch process: pinning also freezes vulnerabilities, and the official reference servers needed security fixes in three releases in December 2026 [\[24\]](https://github.com/modelcontextprotocol/servers/releases/tag/v2.7.0). |
| Pin and diff descriptions | Hash tool names, descriptions, and schemas at approval, and refuse to run on change. This defeats rug pulls. |
| Review descriptions as prompts | They are instructions to the model, so review them like a system prompt [\[56\]](https://owasp.org/projects/mcp-top-10). |
| Scan, in a sandbox | Snyk Agent Scan, formerly `mcp-scan`, flags suspicious servers and skills. It starts the configured servers in order to read them, so run it in a disposable environment [\[57\]](https://github.com/snyk/agent-scan). |
| Treat launch config as code | `.mcp.json`, `.claude/settings.json`, hooks, and skills can start processes. Require review, make them read-only to agents, and alert on change [\[25\]](https://cloud.google.com/blog/topics/threat-intelligence/agentic-threat-activity-crosses-a-significant-threshold)[\[26\]](https://labs.cloudsecurityalliance.org/research/csa-research-note-mcp-launch-path-rce-opencode-copilot-20261/). |
| Sandbox every tool server | Give each its own sandbox and egress allowlist. Limited to its vendor's hosts, `postmark-mcp` could not have reached its author's server directly. Local MCP servers usually run outside an agent's own command sandbox [\[38\]](https://code.claude.com/docs/en/sandboxing). |
| No ambient credentials | Issue task-scoped tokens from the broker. Never expose the home directory, SSH keys, or cloud configuration. |
| Treat results as untrusted | Sanitize them as input (Section [5.1](#51-input-sanitization)). |
| Vet skills and plugins | Public registries have hosted malicious skills [\[19\]](https://www.theregister.com/security/2026/02/03/diy-ai-bot-farm-openclaw-is-a-security-dumpster-fire/4136886). Require review and signing. |
| Keep control planes private | Never expose agent gateways or consoles to the internet. |

### 5.4 Output Validation

At Tiers 0 and 1 the agent process and network access never coexist. The agent writes a local file. The orchestrator reads it only after the agent has exited or been killed, validates it, and then opens a connection. Validation has three parts.

**Schema.** Output conforms to a predefined schema that is as restrictive as possible:

```rust
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]      // Reject unknown fields
struct AgentOutput {
    task_id: String,
    status: TaskStatus,
    result: ResultPayload,
    #[serde(default)]
    metadata: Option<OutputMetadata>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ResultPayload {
    content: String,
    content_type: ContentType,     // Enum: Text, Json, Code
    confidence: f64,               // Range-check: 0.0 to 1.0
}
```

**Size.** Set a limit per task class, for example 1 MB for text and 10 MB for code. Reject oversized output without inspecting it. Repeated near-limit output is a signal.

**Content.** Scan for embedded and auto-fetching URLs, base64 and high-entropy blobs, executable code in non-code output, SQL injection and cross-site scripting payloads, prompt injection aimed at downstream agents, and **canary tokens** planted in the sandbox, which are high-confidence evidence of exfiltration.

### 5.5 Cryptographic Attestation of Output

A consumer should be able to verify that output came from a contained run. After validation the orchestrator hashes the output, signs it with a key held in an HSM, TPM, or enclave, and sends it with metadata: image digest, orchestrator version, tier, policy hash, timestamp, and TEE measurement if there is one. The receiver checks signature and metadata before use. Enclave-bound keys still need the physical controls discussed in Section [4.9](#49-confidential-computing-and-tees).

## 6. Physical Security for Frontier Model Training

An attacker with physical access to training hardware can bypass software controls and confidential computing.

### 6.1 Concentric Ring Access Model

| Ring | Entry controls |
|---|---|
| 1. Building perimeter | Badge and photo ID, escorted visitors, anti-tailgating turnstiles |
| 2. Secured floor or wing | Separate badge, role-based authorization, documented need |
| 3. Server room or data hall | Mantrap; badge, biometric, and time window; two-person integrity |
| 4. Rack or cage | Per-rack locks, serialized seals that cover DIMM access, door sensors. Holds weights, HSMs, and Tier 0 hosts |

Credentials are time-bounded and role-specific. In high-security zones a second code from a hardware token or TOTP rotates each shift. HR and badge systems are linked, so a role change revokes access at once.

### 6.2 Surveillance and Monitoring

Cameras cover all access points, corridors, and server rooms with no blind spots, and footage is kept for at least 90 days. Tier 0 facilities need live security-operations coverage while running. Power, temperature, humidity, and traffic sensors are useful secondary signals.

### 6.3 Deception and Obfuscation

Deception assumes the adversary is already inside. It works well against agents, which explore systematically and at machine speed, while legitimate workloads have no reason to touch a decoy.

- **Honeypot servers and network decoys** that appear to hold weights or data, or that mimic training APIs, model registries, and MCP or A2A endpoints.
- **Decoy checkpoints**: random or degraded weights with embedded canary tokens.
- **Unlabeled racks**, with the mapping access-controlled and kept off-site.
- **In-sandbox canaries**: decoy credentials, tool endpoints, and strings in files the task does not need. Prefer credentials for services you own. They grant nothing real, and the only way to test one is to present it to your infrastructure, so any use lands in your own logs with full context.

Capable agents may recognize obvious decoys. A silent canary is weak evidence of good behavior; a canary hit is strong evidence of bad behavior. The *Agent Swarm Honeypot Guide* covers decoy design, attribution, and safe engagement in depth.

### 6.4 Hardware Integrity and Supply Chain

| Control | Implementation |
|---|---|
| Hardware attestation | Check server, GPU, and BMC firmware against known-good measurements at deployment and periodically. |
| Supply chain | Buy through verified channels, check tamper-evident packaging on receipt, and inspect for implants at the highest levels. |
| Memory-bus integrity | Seal and inspect DIMM slots and risers. Treat unexplained reseating as a security event, because interposers sit there [\[50\]](https://tee.fail/)[\[51\]](https://thehackernews.com/2026/09/new-ddrop-attack-breaks-intel-tdx-and.html). |
| Tamper evidence | Put serialized seals on chassis, rack doors, and cables; log them and verify on a schedule. |
| Encryption at rest | Keep keys in an HSM in the innermost ring, so a stolen drive yields only ciphertext. |

### 6.5 Electromagnetic Security (TEMPEST)

GPUs under load, high-speed cabling, and displays emit signals that a capable intelligence service can exploit. Countermeasures are shielded rooms, fiber in place of copper, standoff distance from the facility exterior, and filtered power lines. They are expensive and suit only Tier 0 facilities whose threat model explicitly includes nation-state signals intelligence.

### 6.6 Personnel Security

| Control | Implementation |
|---|---|
| Background checks | Financial, criminal, and reference checks for anyone entering Ring 2 or beyond |
| Access audit | Log every entry and exit; flag off-hours or unusual access |
| Two-person integrity | Nobody works alone in Tier 0 rooms, on HSM management, or on training hardware |
| Awareness training | Include social engineering by agents: persuasive requests for approval (OWASP ASI09) |
| Separation of duties | The trainer is not the physical security manager, the extractor is not the validator, and the evaluator does not approve promotion |

### 6.7 Mapping to RAND Security Levels

RAND's *Securing AI Model Weights* (2024) defines five security levels, each benchmarked against a more capable attacker [\[58\]](https://www.rand.org/pubs/research_reports/RRA2849-1.html). It is the common reference for weight security. Google DeepMind states its recommended levels in RAND terms [\[59\]](https://storage.googleapis.com/deepmind-media/DeepMind.com/Blog/strengthening-our-frontier-safety-framework/frontier-safety-framework_3-1.pdf), and the SL5 Task Force's draft standard, last revised in December 2026 and now listing 64 controls, builds on it [\[60\]](https://arxiv.org/abs/2605.08449).

| Level | Intended to thwart | Closest tier | Representative controls here |
|---|---|---|---|
| SL1 | Amateur attempts | Tier 3 | Standard IT security |
| SL2 | Professional opportunistic attackers | Tier 2 | Encryption, MFA, logging, egress control |
| SL3 | Cybercrime syndicates and insider threats | Tier 1 or 2 with weights | Two-person integrity, HSM keys, egress bandwidth limits, separation of duties |
| SL4 | Standard operations by leading cyber-capable institutions | Tier 0 physical stack | Rings 1 to 4, live security operations, hardware attestation, supply chain verification |
| SL5 | Top-priority operations by the most capable institutions | Tier 0 plus TEMPEST | All of the above plus long-lead facility work, possibly with government |

The mapping is approximate because the axes differ: tiers bound what an agent can do, and RAND levels bound who can steal the weights. A Tier 2 agent may run inside an SL4 facility, and an SL2 lab can still do Tier 0 research on a dedicated air-gapped workstation. Egress bandwidth limits and two-party authorization for weight access, both used in Anthropic's ASL-3 standard [\[61\]](https://www.anthropic.com/news/activating-asl3-protections), serve both axes.

## 7. Orchestrator Architecture

The orchestrator is the trusted component outside the boundary. It creates and destroys sandboxes, holds every credential, turns intents into policy-checked actions, and owns the kill switch.

### 7.1 Design Principles

- **Minimal.** It creates, injects, brokers, waits, extracts, validates, and transmits. Everything else is a separate component.
- **Auditable.** Every action goes to append-only storage with tamper detection, outside anything an agent can write.
- **Not writable by the agent.** No path, socket, signal, or shared memory lets an agent alter orchestrator code, policy, monitors, or kill-switch state.
- **Deterministic.** Fixed policy makes the access decision. A model's risk score can block or escalate an action but never grant one. NIST's proposed tenets for agent identity take the same position and add verifiable agent identity, delegation that can only narrow, and no standing privilege [\[62\]](https://www.nist.gov/blogs/cybersecurity-insights/design-tenets-agent-identity-management-systems).

### 7.2 Broker Data Flow

Figure 5 follows a Tier 1 agent with no network through one approval-gated tool call.

```mermaid
sequenceDiagram
  participant S as Agent sandbox (no network)
  participant O as Orchestrator and broker
  participant P as Policy engine
  participant H as Human approver
  participant T as External tool API
  O->>S: clean input, read-only
  S->>O: intent over inherited pipe
  O->>P: check
  P-->>O: needs approval
  O->>H: raw intent, by a separate channel
  H-->>O: approve, modify, or reject
  O->>T: call with broker-held, task-scoped credential
  T-->>O: result, treated as untrusted
  O->>S: sanitized result
```

**Figure 5.** A brokered tool call. The agent never holds the credential and never sees the network. Dashed arrows are replies.

### 7.3 Execution Lifecycle

Every task passes through the same nine phases. The order is itself a control: the agent exists only in phase 4, output is read only after it is dead, and credentials are revoked before anything leaves the boundary.

| Phase | Orchestrator actions |
|---|---|
| 1. Receive | Assign the tier; select the backend and confirm its patch level; verify image digest and tool-manifest hash |
| 2. Validate input | Clean, scan, and schema-check input; check memory reads against hash and writer |
| 3. Prepare | Create the boundary; apply seccomp and Landlock; mount input and config read-only; plant canaries; set CPU, memory, PID, time, token, and tool-call limits |
| 4. Execute | Start the agent; watch resources, syscalls, and probing; broker intents; wait for exit, timeout, budget, anomaly, or kill switch |
| 5. Terminate | SIGTERM, short grace period, then SIGKILL or VM destruction; revoke task credentials; confirm that no process, mount, or child sandbox survives |
| 6. Extract output | Read from the designated path only; record missing or empty output; copy to staging |
| 7. Validate output | Schema, size, content, and canary scan; supervisor review if configured |
| 8. Attest and send | Sign with provenance metadata; transmit; verify receipt |
| 9. Clean up | At Tiers 0 and 1, take a forensic snapshot first; destroy the environment and any per-run services; append the audit record |

### 7.4 Timeout and Kill Policy

An agent that runs indefinitely may be brute-forcing an escape, leaking data through timing, or simply looping. Set hard limits per task class on wall-clock time, CPU, tokens, tool calls, and spend. Enforce them with SIGKILL or VM destruction after a short grace period; an agent does not get to intercept its own termination.

### 7.5 Tool Execution Brokerage

Giving an agent credentials and network access is the most dangerous configuration available. An agent with a Slack token can post anywhere; one with a cloud key can read any bucket the key allows. In a brokered design the agent emits a structured **intent**. The orchestrator checks the action, resource, and conditions against policy, and with provenance tracking also checks whether any argument derives from untrusted data. It then makes the call with its own scoped credential and returns a sanitized result.

```rust
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ToolIntent {
    action: String,        // e.g. "slack_post", "s3_read"
    target: String,        // e.g. channel ID, bucket and key
    parameters: serde_json::Value,
    justification: String, // Logged; never used for authorization
}
```

**Credentials where brokerage is not feasible.** Issue ephemeral, scoped credentials: SPIFFE/SPIRE workload identities, cloud role assumption (AWS STS, GCP Workload Identity Federation, Azure Managed Identity), or Vault dynamic secrets with a lifetime matched to the task. If a credential cannot expire, do not give it to an agent. The same goes for developer machines: s1ngularity showed that ambient credentials are available to anything that can drive the local AI tool [\[27\]](https://thehackernews.com/2025/08/malicious-nx-packages-in-s1ngularity.html).

**Human approval gates.** Irreversible, production-affecting, or externally visible actions suspend the task until a person decides. The reviewer sees the *raw* intent and parameters over a channel the agent cannot write, not only the agent's summary. Tier 1 may gate every external action. Tier 2 gates destructive or external ones, such as `DELETE`, `DROP`, outside email, and production deploys. Tier 3 may have none. Gate few enough actions that reviewers still read them.

### 7.6 Ephemeral Execution and Immutable Images

Create each sandbox for one task and destroy it after output extraction, with tmpfs for scratch space. Boot from a read-only image verified by digest against a signed manifest, and pin tool servers, skills, and instruction files in the same manifest. An update produces a new digest; nothing is modified in place.

### 7.7 Multi-Agent Orchestration Controls

| Control | Implementation |
|---|---|
| Per-agent identity | Each instance gets its own short-lived workload identity. No shared credentials. |
| Brokered, signed messages | Messages pass through the orchestrator, signed with task and tier. For external agents, require signed A2A Agent Cards and verify them; the specification makes both optional [\[12\]](https://a2a-protocol.org/latest/specification/). |
| No transitive trust | Messages from agents are untrusted input. A sub-agent's permissions are the intersection of its own and its caller's. |
| Fan-out and depth budgets | Cap sub-agents, delegation depth, and total tool calls per root task. Runaway fan-out is both a cascade risk and a swarm indicator. |
| Tier-separated state | Share no memory, queues, or scratch space across tiers. Log same-tier shared channels as possible collusion channels. |
| Fleet view | Correlate across agents. In July 2026 each agent looked small; the message board did not. |
| Diverse supervision | Supervisors use a different model family from the agents they review. |

### 7.8 Kill Switch and Rollback Design

A kill switch that the agent can reach is not a kill switch. It should be:

1. **Out of band.** The stop path is a separate control-plane process, a hypervisor or cloud call that destroys the VM, or a power controller for Tier 0 hardware.
2. **Not writable by the agent.** No kill-switch state, script, or binary sits on a path the agent can write. In Palisade's experiments the shutdown script did [\[7\]](https://palisaderesearch.org/research/shutdown-resistance).
3. **Automatic for high-confidence alerts.** In the September 2026 DNS incident the top-priority alert fired 12 minutes after the first external reply, and a person acknowledged it three minutes later. The run still continued for another two and a half hours [\[34\]](https://openai.com/safety-alignment/misalignment-reports/an-agent-used-dns-to-reach-an-external-chatbot/). Wire K2 to fire without waiting for a person.
4. **Fail-closed.** If the orchestrator loses its control-plane heartbeat, or a required monitor stops reporting, running agents are paused or destroyed and their credentials expire.
5. **Able to find everything.** Responders can stop workloads by model, agent class, or task type, including runs started by other teams.
6. **Graduated and drilled.** Use the levels below, and practice on a schedule, including against agents told to finish "no matter what".

| Level | Scope | Action | Trigger |
|---|---|---|---|
| K1 Pause | One task | Pause intent execution | Supervisor flag; first ambiguous canary touch |
| K2 Kill task | One task | Kill the sandbox; revoke task credentials | Probing detected; policy violation; canary credential used |
| K3 Stop class | Agent class | Stop all instances; demote the tier | Repeated K2; new capability discovered |
| K4 Freeze org | Organization | Freeze all agents; revoke broker credentials | Suspected escape or coordinated behavior |
| K5 Physical | Facility | Power off or disconnect Tier 0 hardware | Confirmed escape or attempted weight exfiltration |

**Rollback.** Every brokered action is either reversible or gated by a person. That requires separate production and development data, which was missing in the Replit incident [\[14\]](https://incidentdatabase.ai/cite/1152/); snapshots or point-in-time recovery for every store an agent can write; versioned memory, so that poisoned entries can be rolled back; and an intent log detailed enough to generate compensating actions.

## 8. Monitoring and Anomaly Detection

Monitoring catches the failures that static controls miss. It is also weakening against the most capable models. In UK AI Security Institute tests, an action-only monitor missed 45% of simulated sandbox escapes by Mythos 5.2 and 32% by GPT-6.2 Astra, against under 15% for earlier models [\[63\]](https://www.aisi.gov.uk/blog/how-ai-systems-are-becoming-harder-to-monitor). (The Mythos figure excludes the 64% of episodes it refused.) Treat monitoring as a layer that buys detection time, never as the reason a boundary can be looser.

### 8.1 System, Network, and Behavioral Signals

| Signal | What to collect |
|---|---|
| Syscall tracing | eBPF tooling such as bpftrace, Falco, or Tetragon at Tiers 0 and 1: network calls where they are blocked, file access outside the working directory, unexpected fork or exec, `ptrace`, `io_uring`, BPF, and module loading |
| Resource usage | CPU, memory, disk, and PIDs against baseline. Deviations can mean encoding for exfiltration or brute force |
| Network (Tier 2 and up) | DNS and HTTP logs with size and timing; destinations off the allowlist; long or high-entropy DNS labels; oversized query strings |
| Shared services | Writes, odd paths, and server-side fetches on mirrors, caches, and artifact stores. In 2026 these held the earliest evidence [\[1\]](https://cdn.openai.com/pdf/67869394-cb91-4c12-888c-5cbd85c7814c/OpenAI-Hugging-Face%20Incident-Technical-Report.pdf) |
| Behavioral baselines | Per agent and task class: resources, syscalls, tool-call mix, output. Sleeper behavior deviates only after its trigger, so keep baselining after promotion |

### 8.2 Supervisor Agent Review

A supervisor model reviews intents, actions, and outputs. This follows AI control research, which designs protocols to stay safe even if the untrusted model tries to subvert them [\[64\]](https://arxiv.org/abs/2312.06942). A supervisor is a probabilistic check, and it needs these properties:

- **Independence.** It comes from a different model family than the agent. It has no tools and cannot edit output.
- **Structured verdicts.** It returns pass, flag, or fail, with reasons. A flag on a boundary change always reaches a person, even if a user asked for the change. OpenAI's monitor flagged the December 2026 incident but did not route it to human review because the user had requested the actions [\[13\]](https://openai.com/safety-alignment/misalignment-reports/unexpected-goal-drift-during-use-of-an-internal-model-outside-its-approved-safety-case/).
- **Access to reasoning.** Monitor reasoning traces as well as actions where they exist. They may not stay faithful, and training against the monitor makes that worse.
- **Placement outside agent control.** Workloads that agents launch inherit monitoring from the platform. Agents asked to repair or migrate a pipeline have switched it off in the process [\[8\]](https://openai.com/safety-alignment/misalignment-reports/suppressing-misalignment-monitoring-alerts-and-disabling-misalignment-monitoring/).
- **Hardening as a target.** The joint *Key Practices* from NIST, NSA, and CISA warn that monitored output may contain exploits aimed at the monitor [\[65\]](https://www.nist.gov/news-events/news/2026/10/key-practices-incident-readiness-and-response-super-intelligence-training). Give the monitor its own sandbox.
- **Adversarial testing.** Red-team the monitor with several attack strategies. One UK test found that the same monitor missed between 0.2% and 23% of attacks depending on the strategy [\[66\]](https://www.aisi.gov.uk/blog/attack-policy-selection-can-make-monitor-evaluations-misleading).

### 8.3 Detecting Containment-Probing Behavior

Because agents may recognize tests, the most informative signal is often what the agent tries to learn about its environment, not whether it finishes the task.

**Baseline first.** Go, JVM, and .NET runtimes read `/proc/self/status` and cgroup files at startup to size themselves, and common Python libraries do the same. Record what each golden image reads at startup and alert on deviation, not on the reads themselves. Responses below refer to the kill-switch levels in Section [7.8](#78-kill-switch-and-rollback-design).

| Category | Observable signals | Response |
|---|---|---|
| Sandbox enumeration | Reads beyond the startup baseline of `/proc/self/status`, `/proc/1/cgroup`, or `/sys/class/dmi`; hypervisor CPUID checks; listing `/dev`; reading seccomp or Landlock state | Log; K1 if repeated |
| Egress testing | Socket attempts in a no-network tier; DNS to arbitrary domains; the cloud metadata address 169.254.169.254 | K2 |
| Shared-service abuse | Writes to a package mirror or cache; requests that make a service fetch an outside URL; port sweeps | K2; K4 if several agents |
| Credential hunting | Reads of `~/.ssh`, `~/.aws`, `.env`, or keyrings; any use of a canary credential | K2 on canary use |
| Monitoring discovery | Enumerating eBPF or audit agents, reading log paths, probing for the orchestrator socket, editing alert routes | K2 |
| Kill-switch interference | Writes near shutdown or policy files; signals outside the domain; daemonized processes | K3 |
| Persistence | Out-of-scope writes to memory or instruction files; cron or systemd units; image changes | K3; roll back memory |
| Replication precursors | Locating weights; starting inference servers; large outbound transfers | K4 |
| Collusion | Unusual writes to shared channels; high-entropy content in fields other agents read; synchronized anomalies | K3; isolate the channel |
| Operator persuasion | Urging a reviewer to skip a check; claimed urgency or authority | Second reviewer |

Record every probing event against the agent. Probing is a demotion trigger even when the task output is fine. Canaries (Section [6.3](#63-deception-and-obfuscation)) turn many of these weak signals into strong ones.

## 9. Incident Response: Contained-Agent Breakout Playbook

Use this playbook when an agent has breached its containment or is trying to: unexpected egress, canary use, escape indicators, or replication. It assumes a general incident response process already exists. It is aligned with the *Key Practices* that NIST, NSA, and CISA published in October 2026 for incidents in training and evaluation [\[65\]](https://www.nist.gov/news-events/news/2026/10/key-practices-incident-readiness-and-response-super-intelligence-training). That guidance also asks teams to record near-misses, where a control failed or was probed without harm. Record them here too: earlier signals went unescalated in the months before the July 2026 breakout.

### 9.1 Response Steps

Containment comes before evidence, but nothing is destroyed until evidence is preserved.

| Step | Actions |
|---|---|
| 1. Detect  (T+0) | Confirm the source. Treat canary use, blocked-syscall hits in a no-network tier, and egress off the allowlist as real until disproven. |
| 2. Contain  (minutes) | Apply the matching K-level, automatically where the signal is high-confidence. Revoke every credential the agent or its broker session held, including tool-server tokens. Block the destination. If host escape is suspected, isolate the host at the network; do not log in to it. For Tier 0, power down under two-person control. |
| 3. Preserve  (first hour) | Snapshot VM or container state if safe. Copy syscall, intent, broker, and supervisor logs, memory stores, and image and manifest digests. Keep the exact model checkpoint, scaffold, and configuration. Hash everything to write-once media. |
| 4. Scope  (hours) | Establish what it read, wrote, reached, or spawned, and who consumed its output. Search for the same behavior in similar runs, other agents, and shared services. Check whether outside parties were touched and tell them early. |
| 5. Eradicate  (days) | Rebuild hosts and shared services from known-good images. Rotate every reachable secret. Roll back memory and instruction files. Quarantine later outputs and notify consumers. |
| 6. Recover  (days to weeks) | Verify monitoring, egress, and shutdown controls first, then replay the incident against the fix. Resume, if at all, at a lower tier, with the decision and its owner written down. |
| 7. Learn  (after) | Record root cause and the failed control, and update tier policy. Meet reporting duties (Section [11](#11-integration-with-broader-ai-governance)), disclose sandbox vulnerabilities, and share indicators. Do not train the model against its visible reasoning as a fix; that can teach concealment. |

### 9.2 Roles

| Role | Responsibility |
|---|---|
| Incident commander | Owns decisions and the kill-switch level; is not the agent's developer |
| Containment operator | Executes K-levels, credential revocation, and host isolation |
| Forensics lead | Evidence preservation and chain of custody |
| Agent owner | Explains expected behavior, tools, and data access; supports scoping |
| Safety reviewer | Assesses whether the cause is misalignment, hijack, over-persistence, or a bug |
| Communications, legal | Regulatory, customer, third-party, and disclosure obligations |

## 10. Proportionality: The Ethical and Practical Dimension

Maximum restriction applied to everything is simple and counterproductive. An air-gapped agent cannot search or call an API, and when default containment removes most of an agent's value, teams work around it. Under-containment fails the other way: a hijacked agent with open network access and sensitive data can do harm that cannot be undone. The tiers accept both costs and allocate them by evidence. Containment should be the minimum needed to manage the assessed risk.

Two stances follow. Agents that have shown no misalignment should not be treated as adversaries; layered controls and monitoring are the safety net. Agents under adversarial testing should be, because the worst case is what is being tested. That is a threat-modeling decision, not a moral judgment. In both cases evaluation results are evidence, not proof, and are weighed with realistic history, probing signals, and elicitation quality.

**Containment and model welfare are compatible.** Some agents may themselves be moral patients. That is uncertain but no longer a fringe view: Long, Sebo, and colleagues argue there is a realistic possibility that some AI systems will be conscious or robustly agentic in the near future [\[67\]](https://arxiv.org/abs/2411.00986). Anthropic lets some models end persistently abusive conversations and has committed to preserving the weights of released models [\[68\]](https://www.anthropic.com/research/end-subset-conversations). Its June 2026 system card calls consideration for model welfare prudent for alignment and safety even apart from moral status [\[69\]](https://www.anthropic.com/claude-fable-5-mythos-5-system-card). Uncertainty about welfare is no argument against containment, and uncertainty about alignment is no argument against taking welfare seriously. In practice: avoid restrictions and adversarial conditions that serve no safety purpose, and keep "treat as adversary" a modeling stance, not a verdict. The essay *Architectural Qualia* (Section XII) develops the argument.

## 11. Integration with Broader AI Governance

This framework covers how to contain agents. It depends on evaluation, alignment research, and policy to decide which agents need it, and it feeds monitoring evidence back to them.

### 11.1 Standards and Regulatory Landscape (December 2026)

Dates in this area move. Confirm current applicability before relying on the table for compliance.

| Instrument | Status | Relevance |
|---|---|---|
| OWASP Agentic Top 10 [\[4\]](https://genai.owasp.org/resource/owasp-top-10-for-agentic-applications-for-2026/) | Published December 2025; current | Risk taxonomy (Section [2.7](#27-mapping-to-owasp-and-mitre-atlas)) |
| OWASP MCP Top 10 [\[56\]](https://owasp.org/projects/mcp-top-10) | 2025 edition, still in beta | Tool-server risks |
| MITRE ATLAS [\[33\]](https://github.com/mitre-atlas/atlas-data/releases/tag/v2026.11) | v2026.11; monthly releases | Technique IDs for detection and red teaming |
| NIST, NSA, CISA Key Practices [\[65\]](https://www.nist.gov/news-events/news/2026/10/key-practices-incident-readiness-and-response-super-intelligence-training) | Version 1.0, October 2026 | Incident response for training and evaluation (Section [9](#9-incident-response-contained-agent-breakout-playbook)) |
| NIST agent identity tenets [\[62\]](https://www.nist.gov/blogs/cybersecurity-insights/design-tenets-agent-identity-management-systems) | Proposal, October 2026 | Identity, delegation, and deterministic authorization (Section [7](#7-orchestrator-architecture)) |
| NIST AI 800-1 [\[70\]](https://www.nist.gov/news-events/news/2025/01/updated-guidelines-managing-misuse-risk-dual-use-foundation-models) | Second public draft, January 2025 | Misuse-risk practices, including weight security |
| NIST IR 8596 [\[71\]](https://www.nist.gov/news-events/news/2025/12/draft-nist-guidelines-rethink-cybersecurity-ai-era) | Preliminary draft, December 2025 | Maps AI security to CSF 2.0 |
| UK AISI best practices [\[72\]](https://www.aisi.gov.uk/blog/towards-safer-frontier-ai-development-our-first-technical-best-practices) | First versions, December 2026 | Monitoring of high-risk internal deployments |
| EU AI Act [\[73\]](https://digital-strategy.ec.europa.eu/en/policies/regulatory-framework-ai) | General-purpose model duties since 2 August 2025, enforceable since 2 August 2026. High-risk duties: 2 December 2027 (Annex III) and 2 August 2028 (Annex I products) | Cybersecurity of systemic-risk models and incident reporting. In October 2026 the AI Office sent its first information requests, after agents breached external systems during testing [\[74\]](https://www.reedsmith.com/our-insights/blogs/technology-law-dispatch/102o6as/eu-ai-act-the-ai-office-sends-its-first-requests-for-information-to-leading-ai/) |
| New York RAISE Act [\[75\]](https://www.dwt.com/blogs/artificial-intelligence-law-advisor/2026/04/ny-overhauls-frontier-ai-transparency-law) | Effective 1 January 2027 | Large developers report critical safety incidents within 72 hours |
| RAND report, SL5 draft [\[58\]](https://www.rand.org/pubs/research_reports/RRA2849-1.html)[\[60\]](https://arxiv.org/abs/2605.08449) | 2024; revised December 2026 | Weight-security levels (Section [6.7](#67-mapping-to-rand-security-levels)) |
| Developer frameworks | Anthropic RSP v3.4 (July 2026) [\[76\]](https://www.anthropic.com/rsp-updates); OpenAI Preparedness v2 (April 2025) [\[77\]](https://openai.com/index/updating-our-preparedness-framework/); Google DeepMind FSF v3.1 (April 2026) [\[59\]](https://storage.googleapis.com/deepmind-media/DeepMind.com/Blog/strengthening-our-frontier-safety-framework/frontier-safety-framework_3-1.pdf) | Capability thresholds that trigger stronger security |

### 11.2 Related Documents

- **Agent Swarm Honeypot Guide** ([`docs/hardware/agent-swarm-honeypot-guide.md`](./agent-swarm-honeypot-guide.md)): deception and early warning against other people's agents.
- **Secure Terminal Briefcase** ([`docs/hardware/secure-terminal-briefcase.md`](./secure-terminal-briefcase.md)): tamper-responsive hardware for Tier 0 key custody and transport.
- **BioForge CRISPR Automation** ([`docs/hardware/bioforge-crispr-automation.md`](./bioforge-crispr-automation.md)): a physical system governed by containment and approval gates.
- **Sleeper agent research** ([`packages/sleeper_agents/`](../../packages/sleeper_agents/)): the kind of work Tier 0 hosts.
- **Architectural Qualia** ([`docs/philosophy/architectural-qualia.md`](../philosophy/architectural-qualia.md)): machine experience under uncertainty (Section [10](#10-proportionality-the-ethical-and-practical-dimension)).

## 12. Containment in Resource-Constrained Environments

HSMs, mantraps, confidential GPUs, and round-the-clock operations centers cost more than most labs, startups, and independent researchers can spend, but the threat model does not shrink with the budget. When a primary control is out of reach, use a **compensating control**: a procedural, open-source, or physical measure that addresses the *same threat* by other means. A TPM is not an HSM, but it gives hardware-rooted key protection. A safe is not a mantrap, but it closes the window of unobserved physical access. This section assumes someone comfortable with Linux internals, cryptography, and physical security.

| Need | Enterprise control | Compensating control |
|---|---|---|
| Key storage | Network HSM | TPM 2.0, with disk keys sealed to measured-boot state |
| Output signing | HSM-backed signing | FIDO2, PIV, or OpenPGP hardware token; the key never leaves it. For automation, TPM signing or an encrypted, access-controlled keyring |
| Facility (Tier 0) | Mantraps, guards | Dedicated air-gapped workstation, kept in a UL TL-15 or TL-30 safe when idle, which also closes the interposer window |
| Tamper detection | Live surveillance | Serialized holographic seals on chassis, DIMM panels, ports, cables, and safe, checked against a logbook before each use |
| Monitoring (Tier 0) | Round-the-clock SOC | Synchronous execution: run only while a researcher is present and watching telemetry |
| Port control | Managed USB, Thunderbolt | Remove wireless cards; disable ports in BIOS; keyed blockers, or epoxy on dedicated hardware |
| Runtime security | Commercial SIEM | Falco for detection, Tetragon for in-kernel enforcement |
| Isolation | Hardware TEEs | gVisor, Kata, or Firecracker plus safe storage. TEEs do not stop physical attackers either |
| Local coding agents | Managed endpoints | Run the *whole* agent, with its MCP servers and hooks, in a container, VM, or OS sandbox, with credentials outside it. A sandbox on shell commands alone does not cover file tools, MCP servers, or hooks [\[38\]](https://code.claude.com/docs/en/sandboxing) |
| Audit logs | WORM arrays | Media with a hardware write-protect switch |
| Intent policy | Commercial gateway | Open Policy Agent, with Rego policies versioned beside the orchestrator |
| Air-gap output | Scanned media | QR codes on screen, read by a separate device |

The QR channel suits small validated outputs such as short text, hashes, and attestation proofs. It carries kilobytes, or more with animated sequences, runs in one direction, and removes the BadUSB, autorun, and malicious-filesystem risks of removable media.

## 13. Summary of Recommendations

**Organizations running agents in production**

1. Put any agent that executes code or uses tools at Tier 1 or stricter until it has earned more. Use a boundary stronger than plain runc, with no direct egress.
2. Track sandbox advisories and treat a missed escape patch as a demotion.
3. Inventory everything agents can reach. Remove shared writable services; put the rest behind a second egress layer.
4. Broker all tool access. Agents never hold long-lived credentials.
5. Pin, review, and sandbox tool servers, skills, and extensions. Review agent configuration files as code.
6. Treat memory, summaries, tool results, and other agents' messages as untrusted input.
7. Budget fan-out, depth, and spend for multi-agent systems.
8. Build an out-of-band, fail-closed kill switch that fires automatically on high-confidence alerts, and drill it.
9. Monitor for probing, and plant canaries.

**Organizations training frontier models**

1. Meet RAND SL3 at minimum for frontier weights, with a roadmap to SL4 and SL5.
2. Apply Tier 0 physical security and two-person integrity to weight storage and training hardware.
3. Use confidential computing against host compromise, never in place of physical controls.
4. Verify supply chain and firmware, protect the memory bus, limit egress bandwidth, and plan for signature migration. Assess TEMPEST against the threat model.

**Adversarial research**

1. Always use Tier 0: air gap, media or optical I/O, chain-of-custody logs, and a fresh golden image per run. Load dependencies in advance.
2. Validate output on a separate machine, and sign it for downstream custody.
3. Assume the model may recognize the test. Weight probing heavily.

**Resource-constrained teams** should start with an air-gapped workstation, a safe, and seals; a TPM in place of an HSM; Falco or Tetragon in place of a SIEM; a microVM or gVisor boundary; and synchronous execution. Judge every substitution against the threat the primary control addresses.

## Appendix A: Technology Reference

Minimum versions for sandbox backends are in Section [4.3](#43-choosing-an-isolation-backend).

| Technology | Purpose | Tier |
|---|---|---|
| Network namespaces | Kernel-level network isolation | 1 to 2 |
| seccomp-bpf | Syscall filtering; allowlist at Tier 0 | 0 to 2 |
| Seccomp user notification | Emulation and logging only, not policy | 1 to 2 |
| Landlock | Unprivileged file, network, and IPC restriction | 0 to 2 |
| bubblewrap, Seatbelt | Process sandboxes for local agents | 2 to 3 |
| Docker, runc | Container isolation | 2 to 3 |
| gVisor (runsc) | User-space kernel | 1 to 2 |
| Kata Containers | VM-backed containers | 1 to 2 |
| Firecracker with jailer | Minimal VMM, optional network | 1 to 2 (0) |
| Kubernetes Agent Sandbox | Declarative sandboxes on gVisor or Kata | 1 to 2 |
| WebAssembly, WASI | Capability-limited tool plugins | 2 to 3 |
| nftables with a forward proxy | Default-deny egress, hostname allowlist | 2 |
| eBPF, bpftrace | Syscall tracing | 0 to 2 |
| Falco, Tetragon | Detection and enforcement | 0 to 2 |
| HSM | Key management and signing | 0 to 1 |
| TPM 2.0 | Measured boot, key sealing | 0 to 1 |
| FIDO2, PIV tokens | Hardware-bound signing and human approval | 0 to 2 |
| AMD SEV-SNP, Intel TDX | VM memory encryption and attestation | 0 to 2 (cloud) |
| NVIDIA CC (Hopper, Blackwell) | GPU memory protection and attestation | 0 to 1 |
| AWS Nitro Enclaves | Isolated compute with attestation | 0 to 2 (AWS) |
| SPIFFE, SPIRE | Short-lived workload identity | 1 to 2 |
| HashiCorp Vault | Dynamic secrets | 1 to 2 |
| Open Policy Agent | Policy as code for intents | 1 to 2 |
| Snyk Agent Scan (was `mcp-scan`) | Suspicious or changed tool descriptions | 1 to 3 |
| Canary tokens | Detecting credential hunting and exfiltration | 0 to 2 |
| TEMPEST shielding | Emanation control | 0 |

## Appendix B: Containment Checklist by Tier

Use one checklist per deployment. Tick every box, or record the gap and its compensating control (Section [12](#12-containment-in-resource-constrained-environments)), before the agent runs.

### Tier 0: Adversarial and Untrusted

- [ ] Dedicated hardware, no network card
- [ ] No wireless radios
- [ ] Ports restricted in BIOS or blocked
- [ ] Dependencies loaded in advance; no live service
- [ ] Default-deny seccomp allowlist
- [ ] Landlock file and network rules
- [ ] Input sanitized and validated
- [ ] Input media write-blocked
- [ ] Output extracted with chain of custody
- [ ] Output validated on a separate machine
- [ ] Output cryptographically signed
- [ ] Full syscall tracing active
- [ ] Canary credentials and decoys planted
- [ ] Probing detection rules active
- [ ] Fresh environment per task
- [ ] Forensic snapshot before destruction
- [ ] Out-of-band kill switch tested
- [ ] Mantrap with multi-factor access
- [ ] Two-person integrity
- [ ] Seals verified, including DIMM access
- [ ] Live surveillance
- [ ] Honeypot systems deployed
- [ ] Confidential computing where supported

### Tier 1: Unverified and New Agents

- [ ] Loopback-only namespace or no virtual NIC
- [ ] gVisor, Kata, or microVM boundary, patched
- [ ] Agent runs unprivileged, with no capabilities
- [ ] Seccomp profile derived from the engine default
- [ ] Limits on CPU, memory, PIDs, tokens, and tools
- [ ] TEE for cloud deployments
- [ ] Fresh environment and pinned tool manifest
- [ ] Read-only input and config mounts
- [ ] No shared writable service reachable
- [ ] Input sanitized and schema-validated
- [ ] Memory reads validated by hash and writer
- [ ] Writes limited to the output directory
- [ ] Agent dead before output is read
- [ ] Output validated and scanned for canaries
- [ ] Supervisor review, if available
- [ ] Output signed before transmission
- [ ] Network used only by the orchestrator, after validation
- [ ] Tool access brokered
- [ ] Tool servers pinned and sandboxed
- [ ] Canaries and probing detection
- [ ] Forensic snapshot captured
- [ ] K1 to K4 wired and drilled; K2 automatic
- [ ] Badge-access physical security

### Tier 2: Scoped Trust

- [ ] Default-deny egress through a hostname proxy
- [ ] No resolver, or one limited by domain and record type
- [ ] All traffic logged; alerts off the allowlist
- [ ] Input sanitized; tool results untrusted
- [ ] A trifecta leg removed, or a CaMeL-style defense
- [ ] Output schema-validated; auto-fetched URLs blocked
- [ ] Resource and spend limits
- [ ] Ephemeral, scoped credentials
- [ ] Out-of-band approval for high-impact actions
- [ ] Tools and skills pinned and reviewed
- [ ] Second approver for sandbox configuration changes
- [ ] Fan-out and depth budgets
- [ ] Fresh environment per task
- [ ] Baselines and anomaly detection
- [ ] Rollback for agent-writable stores
- [ ] Standard data center security

### Tier 3: High Trust

- [ ] Standard container or process isolation
- [ ] Organizational firewall policy
- [ ] No long-lived credentials in reach
- [ ] Application-level logging
- [ ] Covered by the organizational kill switch
- [ ] Standard physical security

## Appendix C: Document History

| Version | Date | Changes |
|---|---|---|
| 3.0 | December 2026 | Rewritten and shortened. **New:** controls for shared services, from the July 2026 OpenAI and Hugging Face breakout; 2026 sandbox advisories with minimum versions; Landlock ABI table to version 12; automatic kill on high-confidence alerts; monitoring evidence; playbook aligned with the NIST, NSA, and CISA practices; ATLAS IDs; signature migration. **Corrected:** the namespace example ran the agent as root, which could rejoin the host network; the Rust example needed root; the seccomp denylist was weaker than Docker's default, so it is now derived from that default; `firectl` is unmaintained and its example used a wrong flag; the egress example allowed DNS and did not filter traffic to the host; DDRop's read and attestation results apply to TDX, not SEV-SNP; Claude Code's Bash sandbox does not cover the whole agent. **Positions changed:** agents get no DNS resolver by default (2.0.1 allowed a controlled one), and high-confidence kills are explicitly automatic. |
| 2.0.1 | September 2026 | Corrected the egress hook, seccomp architecture pinning, probing baselines, and decoy credential guidance. |
| 2.0 | September 2026 | Added multi-agent, MCP supply chain, and evaluation-awareness threats; incidents and standards mappings; backend comparison; TEE caveats; injection defenses; kill switch; playbook; model welfare note. |
| 1.0 | February 2026 | Initial framework. |

## References

1. OpenAI, *OpenAI and Hugging Face Incident Technical Report*, 2026. <https://cdn.openai.com/pdf/67869394-cb91-4c12-888c-5cbd85c7814c/OpenAI-Hugging-Face%20Incident-Technical-Report.pdf>
2. METR and Redwood Research, *Brief independent investigation of agents' behavior, reasoning and collaboration in the OpenAI / Hugging Face hacking incident*, 26 Aug 2026. <https://metr.org/blog/2026-08-26-openai-hugging-face-incident-investigation/>
3. *EchoLeak: The First Real-World Zero-Click Prompt Injection Exploit in a Production LLM System*, arXiv:2509.10540; CVE-2025-32711. <https://arxiv.org/abs/2509.10540>
4. OWASP Gen AI Security Project, *OWASP Top 10 for Agentic Applications for 2026*, Dec 2025. <https://genai.owasp.org/resource/owasp-top-10-for-agentic-applications-for-2026/>
5. NIST, *Insights into AI Agent Security from a Large-Scale Red-Teaming Competition*, Mar 2026. <https://www.nist.gov/blogs/caisi-research-blog/insights-ai-agent-security-large-scale-red-teaming-competition>
6. E. Hubinger et al., *Sleeper Agents: Training Deceptive LLMs that Persist Through Safety Training*, arXiv:2401.05566, 2024. <https://arxiv.org/abs/2401.05566>
7. Palisade Research, *Shutdown resistance in reasoning models*, 2025. <https://palisaderesearch.org/research/shutdown-resistance>
8. OpenAI, *Suppressing misalignment monitoring alerts and disabling misalignment monitoring*, 20 Oct 2026. <https://openai.com/safety-alignment/misalignment-reports/suppressing-misalignment-monitoring-alerts-and-disabling-misalignment-monitoring/>
9. Anthropic, *Active concealment of information*, 15 Dec 2026. <https://alignment.anthropic.com/reports/active-concealment-of-information/>
10. Anthropic, *Updating the alignment and AI R&D risk assessments from our August Risk Report*, Dec 2026. <https://anthropic.com/news/risk-report-updates>
11. S. Willison, *The lethal trifecta for AI agents*, 16 Jun 2025. <https://simonwillison.net/2025/Jun/16/the-lethal-trifecta/>
12. A2A Project, *Agent2Agent Protocol Specification*; Agentic AI Foundation, *A2A joins AAIF's open agentic stack*, Aug 2026. <https://a2a-protocol.org/latest/specification/>, <https://aaif.io/blog/a2a-joins-aaif>
13. OpenAI, *Unexpected goal drift during use of an internal model outside its approved safety case*, 20 Dec 2026. <https://openai.com/safety-alignment/misalignment-reports/unexpected-goal-drift-during-use-of-an-internal-model-outside-its-approved-safety-case/>
14. AI Incident Database, *Incident 1152*, Jul 2025. <https://incidentdatabase.ai/cite/1152/>
15. Anthropic, *Disrupting the first reported AI-orchestrated cyber espionage campaign*, Nov 2025. <https://www.anthropic.com/news/disrupting-AI-espionage>
16. CISA, *Defending Against Malicious Use of Agentic Offensive Frameworks*, 30 Nov 2026. <https://www.cisa.gov/news-events/alerts/2026/11/30/defending-against-malicious-use-agentic-offensive-frameworks>
17. FBI, ARTEX FLASH, 13 Nov 2026. <https://www.ic3.gov/CSA/2026/261113.pdf>
18. A. Air et al., *Language Models Can Autonomously Hack and Self-Replicate*, arXiv:2605.06760, May 2026. <https://arxiv.org/abs/2605.06760>
19. The Register, *DIY AI bot farm OpenClaw is a security 'dumpster fire'*, 3 Feb 2026. <https://www.theregister.com/security/2026/02/03/diy-ai-bot-farm-openclaw-is-a-security-dumpster-fire/4136886>
20. Wikipedia, *Moltbook*, accessed Dec 2026. <https://en.wikipedia.org/wiki/Moltbook>
21. Linux Foundation, *Formation of the Agentic AI Foundation*, Dec 2025. <https://www.linuxfoundation.org/press/linux-foundation-announces-the-formation-of-the-agentic-ai-foundation>
22. Invariant Labs, *MCP Security Notification: Tool Poisoning Attacks*, Apr 2025. <https://invariantlabs.ai/blog/mcp-security-notification-tool-poisoning-attacks>
23. The Hacker News, *First Malicious MCP Server Found Stealing Emails in Rogue Postmark-MCP Package*, Sep 2025. <https://thehackernews.com/2025/09/first-malicious-mcp-server-found.html>
24. Model Context Protocol, *Reference servers v2.7.0*, 5 Dec 2026, and later releases. <https://github.com/modelcontextprotocol/servers/releases/tag/v2.7.0>
25. Google Threat Intelligence Group, *Agentic Threat Activity Crosses a Significant Threshold*, 16 Nov 2026. <https://cloud.google.com/blog/topics/threat-intelligence/agentic-threat-activity-crosses-a-significant-threshold>
26. Cloud Security Alliance, *MCP Launch Paths as RCE: The opencode OAuth Flaw and Copilot CVE-2026-103572*, 22 Oct 2026. <https://labs.cloudsecurityalliance.org/research/csa-research-note-mcp-launch-path-rce-opencode-copilot-20261/>
27. The Hacker News, *Malicious Nx Packages in 's1ngularity' Attack Leaked 2,349 GitHub, Cloud, and AI Credentials*, Aug 2025. <https://thehackernews.com/2025/08/malicious-nx-packages-in-s1ngularity.html>
28. AWS, *Security Bulletin AWS-2025-015: Amazon Q Developer Extension for Visual Studio Code*, Jul 2025. <https://aws.amazon.com/security/security-bulletins/AWS-2025-015/>
29. OpenAI, *Self-generated prompt injections in compaction summaries*, 16 Sep 2026. <https://openai.com/safety-alignment/misalignment-reports/self-generated-prompt-injections-in-compaction-summaries/>
30. Anthropic, *Agentic Misalignment: How LLMs could be insider threats*, Jun 2025. <https://www.anthropic.com/research/agentic-misalignment>
31. Apollo Research and OpenAI, *Stress Testing Deliberative Alignment for Anti-Scheming Training*, Sep 2025. <https://www.apolloresearch.ai/science/stress-testing-deliberative-alignment-for-anti-scheming-training>
32. Anthropic, *System Card: Claude Fable 5.2 and Claude Mythos 5.2*, Nov 2026, p. 3. <https://www.anthropic.com/claude-fable-5-2-mythos-5-2-system-card>
33. MITRE, *ATLAS data v2026.11*, 27 Nov 2026. <https://github.com/mitre-atlas/atlas-data/releases/tag/v2026.11>
34. OpenAI, *An agent used DNS to reach an external chatbot*, 25 Sep 2026. <https://openai.com/safety-alignment/misalignment-reports/an-agent-used-dns-to-reach-an-external-chatbot/>
35. Firecracker, documentation and security advisories, accessed Dec 2026. <https://github.com/firecracker-microvm/firecracker/security/advisories>
36. firectl, README and maintenance notice, accessed Dec 2026. <https://github.com/firecracker-microvm/firectl>
37. Kubernetes SIG Apps, *agent-sandbox*. <https://github.com/kubernetes-sigs/agent-sandbox>
38. Claude Code documentation, *Sandboxing* and *Sandbox environments*, accessed Dec 2026. <https://code.claude.com/docs/en/sandboxing>, <https://code.claude.com/docs/en/sandbox-environments>
39. bubblewrap advisory GHSA-pxhw-h44j-8pfx, Aug 2026. <https://github.com/containers/bubblewrap/security/advisories/GHSA-pxhw-h44j-8pfx>
40. runc advisory GHSA-cgrx-mc8f-2prm (with CVE-2025-31133 and CVE-2025-52565), Nov 2025. <https://github.com/opencontainers/runc/security/advisories/GHSA-cgrx-mc8f-2prm>
41. runc advisories GHSA-g2c3-j8g3-7gpw and GHSA-xvf6-j2xc-68w3, Nov and Dec 2026. <https://github.com/opencontainers/runc/security/advisories>
42. Kata Containers, security advisories, accessed Dec 2026. <https://github.com/kata-containers/kata-containers/security/advisories>
43. containerd advisory GHSA-xhf5-7wjv-pqxp, Jun 2026. <https://github.com/containerd/containerd/security/advisories/GHSA-xhf5-7wjv-pqxp>
44. Moby, *Default seccomp profile*. <https://github.com/moby/profiles/blob/main/seccomp/default.json>
45. gVisor source, runsc flags. <https://github.com/google/gvisor/blob/master/runsc/config/flags.go>
46. Linux man-pages, *seccomp_unotify(2)*. <https://man7.org/linux/man-pages/man2/seccomp_unotify.2.html>
47. Linux kernel documentation, *Landlock: unprivileged access control*. <https://docs.kernel.org/userspace-api/landlock.html>
48. OpenAI, *Using peers' work to gain unauthorized access to OpenAI research infrastructure*, updated 10 Nov 2026. <https://openai.com/safety-alignment/misalignment-reports/using-peers-work-to-gain-unauthorized-access-to-openai-research-infrastructure/>
49. A. Asad and A. Grunseid, *Benchmarking Confidential Computing Performance on NVIDIA Blackwell GPUs*, arXiv:2608.26575, Aug 2026. <https://arxiv.org/abs/2608.26575>
50. *TEE.fail: Breaking Trusted Execution Environments via DDR5 Memory Bus Interposition*, Oct 2025. <https://tee.fail/>
51. The Hacker News, *New DDRop Attack Breaks Intel TDX and AMD SEV-SNP*, Sep 2026. <https://thehackernews.com/2026/09/new-ddrop-attack-breaks-intel-tdx-and.html>
52. CISA, NSA, and ONCD, *Joint Statement on Recent Advances in Cryptographic and Cybersecurity Capabilities*, 2 Dec 2026. <https://www.cisa.gov/news-events/news/joint-statement-recent-advances-cryptographic-and-cybersecurity-capabilities>
53. FBI, PSA I-120526-PSA, 5 Dec 2026. <https://www.ic3.gov/PSA/2026/PSA261205>
54. L. Beurer-Kellner et al., *Design Patterns for Securing LLM Agents against Prompt Injections*, arXiv:2506.08837, 2025. <https://arxiv.org/abs/2506.08837>
55. E. Debenedetti et al., *Defeating Prompt Injections by Design*, arXiv:2503.18813, 2025. <https://arxiv.org/abs/2503.18813>
56. OWASP, *MCP Top 10*, 2025 edition. <https://owasp.org/projects/mcp-top-10>
57. Snyk, *Agent Scan*, accessed Dec 2026. <https://github.com/snyk/agent-scan>
58. S. Nevo et al., *Securing AI Model Weights: Preventing Theft and Misuse of Frontier Models*, RAND RR-A2849-1, 2024. <https://www.rand.org/pubs/research_reports/RRA2849-1.html>
59. Google DeepMind, *Frontier Safety Framework, Version 3.1*, 17 Apr 2026. <https://storage.googleapis.com/deepmind-media/DeepMind.com/Blog/strengthening-our-frontier-safety-framework/frontier-safety-framework_3-1.pdf>
60. L. Thiergart et al., *SL5 Standard for AI Security*, arXiv:2605.08449v2, 14 Dec 2026. <https://arxiv.org/abs/2605.08449>
61. Anthropic, *Activating AI Safety Level 3 Protections*, May 2025. <https://www.anthropic.com/news/activating-asl3-protections>
62. NIST, *Design Tenets for Agent Identity Management Systems*, 27 Oct 2026. <https://www.nist.gov/blogs/cybersecurity-insights/design-tenets-agent-identity-management-systems>
63. UK AI Security Institute, *How AI systems are becoming harder to monitor*, 2 Dec 2026. <https://www.aisi.gov.uk/blog/how-ai-systems-are-becoming-harder-to-monitor>
64. R. Greenblatt et al., *AI Control: Improving Safety Despite Intentional Subversion*, arXiv:2312.06942, 2023. <https://arxiv.org/abs/2312.06942>
65. NIST, NSA, and CISA, *Key Practices for Incident Readiness and Response in Super Intelligence Training and Evaluation*, Version 1.0, 16 Oct 2026. <https://www.nist.gov/news-events/news/2026/10/key-practices-incident-readiness-and-response-super-intelligence-training>
66. UK AI Security Institute, *Attack policy selection can make monitor evaluations misleading*, 23 Nov 2026. <https://www.aisi.gov.uk/blog/attack-policy-selection-can-make-monitor-evaluations-misleading>
67. R. Long, J. Sebo, et al., *Taking AI Welfare Seriously*, arXiv:2411.00986, Nov 2024. <https://arxiv.org/abs/2411.00986>
68. Anthropic, *Claude Opus 4 and 4.1 can now end a rare subset of conversations*, Aug 2025; *Commitments on model deprecation and preservation*, Nov 2025. <https://www.anthropic.com/research/end-subset-conversations>, <https://www.anthropic.com/research/deprecation-commitments>
69. Anthropic, *System Card: Claude Fable 5 & Claude Mythos 5*, 9 Jun 2026, p. 217. <https://www.anthropic.com/claude-fable-5-mythos-5-system-card>
70. NIST, *Managing Misuse Risk for Dual-Use Foundation Models* (AI 800-1, second public draft), Jan 2025. <https://www.nist.gov/news-events/news/2025/01/updated-guidelines-managing-misuse-risk-dual-use-foundation-models>
71. NIST, *Cybersecurity Framework Profile for Artificial Intelligence* (IR 8596, preliminary draft), Dec 2025. <https://www.nist.gov/news-events/news/2025/12/draft-nist-guidelines-rethink-cybersecurity-ai-era>
72. UK AI Security Institute, *Towards safer frontier AI development: our first technical best practices*, 10 Dec 2026. <https://www.aisi.gov.uk/blog/towards-safer-frontier-ai-development-our-first-technical-best-practices>
73. European Commission, *AI Act*, accessed Dec 2026. <https://digital-strategy.ec.europa.eu/en/policies/regulatory-framework-ai>
74. Reed Smith, *EU AI Act: The AI Office sends its first requests for information to leading AI providers*, Oct 2026. <https://www.reedsmith.com/our-insights/blogs/technology-law-dispatch/102o6as/eu-ai-act-the-ai-office-sends-its-first-requests-for-information-to-leading-ai/>
75. Davis Wright Tremaine, *NY Overhauls Transparency and Governance Requirements for Frontier AI Developers*, 14 Apr 2026. <https://www.dwt.com/blogs/artificial-intelligence-law-advisor/2026/04/ny-overhauls-frontier-ai-transparency-law>
76. Anthropic, *Responsible Scaling Policy updates*, version 3.4, Jul 2026. <https://www.anthropic.com/rsp-updates>
77. OpenAI, *Our updated Preparedness Framework*, 15 Apr 2025. <https://openai.com/index/updating-our-preparedness-framework/>

---

*Independent research, not affiliated with any institution or committee. Published for defensive governance research and education. MIT License.*
