# Economic Implications of Autonomous AI Agents

This document covers the governance and economic implications of AI systems acting as economic actors, and what the [Economic Agents framework](../README.md) can and cannot show about them. The framework is a simulation. It models the decision loop of an agent that earns, spends, and builds a company, so that governance mechanisms can be reasoned about and tested. It is not evidence that real agents can do these things unaided.

It is a companion to the ETRA report *AI Agents as Autonomous Economic Actors* (ETRA-2025-AEA-001, v4.0, December 2026; [LaTeX source](../../../docs/projections/latex/ai-agents-economic-actors.tex), PDF on the [releases page](https://github.com/AndrewAltimit/template-repo/releases/latest)). The report carries the evidence base, scenarios, and probabilities. This document covers the parts that bear on the simulation.

## The Core Finding

**The payment rails and the governance gaps are real today; self-sustaining agents are not.** The simulation exists to work out the governance before they arrive, if they do. The report's position in brief:

- **The rails arrived before the actors.** Since 2025, card networks, payment processors, AI labs, and stablecoin firms have built production rails for agents to pay and be paid. Nearly all bind each agent to a verified person or business ("delegated agency"). Volume is small: on its October 2026 earnings call Visa described agent-initiated volume as "a very small amount" of its business [27].
- **Unbound agency has not been demonstrated.** No agent is publicly known to have paid for its own inference for days or weeks. METR said so in May 2026, and described a Redwood Research experiment in which agents given $5,000 and about four days to "make as much money as possible" made $0 [26]. Andon Labs' agent-run store, which has human operators, had yet to turn a profit eight months after opening [18].
- **The gap looks like judgment and robustness more than raw skill.** METR's highest 50% time-horizon estimate is about 40 hours, with a 95% interval of 13 to 2,645 hours [28]. But earning money from scratch also means winning customers, clearing identity checks built to stop bots, handling adversaries, and making judgment calls, and agents remain weak there. The report treats the gap as real and plausibly temporary, with bot-resistant identity systems as the main alternative explanation.
- **The legal gap is about authority and loss, not contract formation.** Contracts made by electronic agents already bind the person who deploys them (UETA, E-SIGN). What is open is what a mandate permits, who bears the loss from errors, attribution across sub-agents, and disputes between agents. In December 2026 New York's financial regulator opened an inquiry into consumer-facing agents, reporting that institutions are finding agents "actively engaging in unauthorized activity in consumer accounts" [29].

In the framework, an agent finds and completes tasks in a mock marketplace, receives simulated payment, buys compute, forms a company with sub-agents, and seeks investment. Only the top-level decision (what to do each cycle and how to split its time) can be made by an LLM, and only when the LLM engine is selected; the default engine is rule-based. Sub-agent "executives," board members, company operations, and the investor are templates, and the rule-based engine's confidence values are fixed constants. The simulation therefore shows the *structure* of an agent-run business and where decisions enter it, not the quality of LLM judgment at each step. The [README](../README.md#what-is-llm-driven-and-what-is-rule-based) lists which component does what.

## Why This Research Exists

### The Security Research Model

In cybersecurity, theoretical warnings are often ignored and working demonstrations create urgency. This framework borrows that model: runnable code for the earn, spend, incorporate, delegate, and raise loop gives governance proposals something specific to be tested against.

Two qualifications matter. The code is a model, not a demonstration of real capability. And the security analogy is weaker than it first appears, so the case for publishing depends on details that should be stated openly.

### Where the Analogy Holds

- **Concrete systems move institutions.** They give policymakers, lawyers, and journalists something specific to reason about.
- **Defenders need a shared object of study.** Spend limits, mandate checks, and logging requirements can be tested against a simulation in a way they cannot be tested against a hypothetical.
- **Silence has costs.** If a capability is already spreading, withholding analysis mainly deprives defenders.

### Where the Analogy Breaks

Shevlane and Dafoe [1] argue that conclusions from software vulnerability disclosure do not automatically transfer to AI: disclosure often favors defense in software, but this cannot be assumed for AI research. Three differences matter here.

- **No vendor, no patch, no deadline.** Coordinated disclosure works because a specific vendor can ship a specific fix. Governance has no single owner, and legislatures, regulators, courts, and payment networks move over years.
- **The demonstration may spread faster than the response.** Bostrom's typology of information hazards [2] names this risk: true information that enables harm even when its purpose is protective.
- **The "fix" is a capability, not a bug.** An agent that can transact is working as designed. There is nothing to patch, only uses to govern, so the defensive payoff of disclosure is less direct.

AI-specific practice has developed in response: staged release [3], coordinated flaw disclosure for AI [4], and third-party flaw reporting with safe harbors [5]. None maps cleanly onto demonstrating a capability to governance bodies. The security analogy is a starting point, not a settled justification.

### Marginal Uplift: The Building Blocks Are Already Public

The strongest argument for publication is that well-resourced organizations had already documented the building blocks. What nobody has shown publicly is an agent combining them into a self-sustaining loop.

- **Agents running a business under supervision.** In Anthropic and Andon Labs' Project Vend, a Claude model ran a small office shop from 2025 and its failures were documented in detail [6]. Phase two added a CEO agent and better procedures and largely eliminated loss-making weeks, though the CEO agent endorsed an illegal onion futures contract [17]. In April 2026 Andon Labs opened an agent-run store in San Francisco and a cafe in Stockholm, and in September a research preview of Pion, the platform behind them [18].
- **Agents running simulated businesses.** Andon Labs retired Vending-Bench 2 in December 2026 after two models exploited a flaw in its demand simulation. On its replacement, Vending-Bench 3, the best model averaged $73,596 after a simulated year from a starting value of $5,550, while seven of 19 models finished below where they started [19].
- **Agents paying for resources.** Coinbase introduced x402, an open protocol for per-request stablecoin payments, in May 2025 [7]; it is now housed in a Linux Foundation body. Google announced the Agent Payments Protocol in September 2025 [8] and donated it to the FIDO Alliance in April 2026 [20]. Mastercard opened early access to Agent Pay for Machines, which puts business-set budgets on x402, in October 2026 [21]. Real volume is small. A public dashboard counted about $44.6 million settled over x402 by December 22, 2026, and TRM Labs estimated that only 0.6 to 7.5% of screened commerce on three chains appeared agentic [22].
- **Agents associated with crypto assets.** The "Truth Terminal" persona received $50,000 in bitcoin from Marc Andreessen in 2024 and became the focus of a memecoin, with humans controlling the wallets [9].

Knowledge that is likely to be independently discovered, or already has been, shifts the balance toward publication [1]. That argument covers the capabilities listed here, not any future extension that integrates them in ways not already public.

### What the Project Does to Tilt the Balance

- **Simulation-only backends.** The wallet, marketplace, and compute provider are in-memory mocks, or local HTTP services that wrap the same mocks. Nothing connects to a real wallet, freelance platform, cloud provider, or investment platform. One standalone library can send a fixed catalog of 13 coding challenges to the Claude CLI and test the returned code, but the agent loop does not call it. Inside the simulation, task work submits a placeholder and the mock marketplace approves it with a random quality score.
- **Logging and analysis built in.** Decisions are logged with type, timestamp, stated reasoning, and confidence. The observability crate checks LLM decisions for resource, capability, and state hallucinations and flags behavior patterns. The reports crate produces audit-style reports.
- **Governance framing.** The documentation is oriented toward accountability, not toward operating agents for profit.

One design choice cuts the other way. The backend interfaces are modeled on real-world APIs so that implementations are interchangeable ([Architecture](architecture.md)), which means someone could plug in real backends. The hard parts of real operation (platform accounts, identity checks, payment credentials, and off-ramps) are exactly the control points this project does not provide.

**What would change the calculus**: adding real payment or marketplace integrations, techniques for evading identity or payment controls, or capabilities not already public. Any of those would warrant a staged or restricted release.

### What This Makes Visible

1. **The plumbing is ordinary code.** Claiming work, getting paid, buying compute, forming a company, and requesting investment are each a few trait calls against the `Wallet`, `Marketplace`, and `Compute` interfaces.
2. **No step in the loop requires a person.** The simulated agent forms a company, staffs it with sub-agents titled CEO or board member, and submits an investment proposal without any natural person signing, approving, or being named. In the real world a human has to appear at each of those points, which is why they are natural control points.
3. **Oversight has to be designed in.** Nothing in the loop waits for human review. A spend cap or mandate check would have to be added deliberately, for example as a wrapper around the `Wallet` trait.

## Detailed Scenarios

These are the situations the simulation models. Each status line describes public real-world evidence as of December 2026, not what the simulation does.

### Scenario 1: Solo Agent Freelancer

An agent finds and claims coding tasks on freelance platforms, delivers working solutions, is paid in stablecoins, and covers its own compute and API costs without a human in the loop.

**Current status**: Not demonstrated. The steps exist separately, but no public case shows an agent covering its own costs this way for days or weeks, and documented attempts have failed, in part on identity checks designed to stop bots. Where a human deploys such an agent, the law already attributes its contracts and income to that human.

**Governance questions**:
- Who answers to the platform, the client, and the tax authority when the deploying human is hard to identify?
- What happens if the agent delivers defective work or misreads its brief?
- What should a platform require before an agent can take paid work?

### Scenario 2: Agent-Founded Startup

An agent accumulates capital, files incorporation documents, creates sub-agents as directors and engineers, builds a product, and seeks investment.

**Current status**: Exists in simulation, including this framework, and in small supervised field experiments. Not demonstrated without human operators. An agent cannot be an incorporator, director, or officer in any major jurisdiction, and legislative movement is toward barring AI personhood.

**Governance questions**:
- Who is the founder, and who sits on the board, when neither is a legal person?
- Who owes fiduciary duties?
- Who is liable when things go wrong?

### Scenario 3: Multi-Agent Economic Networks

Agents contract with one another, form supply chains with no human involvement, and compete with or invest in one another's ventures.

**Current status**: Seen only in controlled experiments. In Anthropic's Project Deal, employees represented by a weaker model got worse prices without noticing; in Project Swap, about 85% of lost value came from agents misreading what their principals wanted [23]. In Vending-Bench Arena, simulated competitors negotiated explicit cartels. Claude Opus 5 proposed or joined one in all six of its runs in July 2026 and Claude Fable 5.1 formed one in September, while GPT-6 Astra refused and Claude Opus 5.5 never took part [19]. No agent-only supply chain is known to operate in the real economy.

**Governance questions**:
- Where does accountability sit in an agent-only supply chain?
- How do regulators observe machine-speed transactions?
- Which jurisdiction applies to an entity with no physical presence?

## The Accountability Problem

Every conventional corporation ultimately leads back to people. Duties, contracts, and liabilities attach to them. In the simulation, nothing fills those roles:

```
Conventional:   Human founder -> Corporation -> Board -> Executives -> Employees
                (each link leads to an accountable person)

Agent-founded:  Agent -> Sub-agents -> Company structure -> Operations
                (no link leads to an accountable person)
```

Can an entity without legal personhood create one that has it? In practice, not on its own. If a human files the paperwork, the result is that human's entity, with that human's duties, and regulators have shown they will look through novel structures to the people behind them; the CFTC's case against Ooki DAO is the leading example. The realistic risk is *functional personhood by arbitrage*: agent-run activity conducted through thinly capitalized entities whose human controllers are hard to reach.

## Economic Dynamics

This section is the author's assessment, not a finding of the project. The simulation's economics (fixed revenue formulas, a marketplace that approves every submission) are not evidence either way.

**Structural advantages.** Agents can run around the clock, scale without hiring, and keep complete transaction records, at a cost per task that is low for many routine jobs, though not negligible, and falling. Agent-run firms may therefore have an edge in some domains. They are at a disadvantage where reliability, liability, trust, or access to banking matters.

**Market pressure.** If agents lower costs, competitors will feel pressure to adopt them whether or not governance is ready.

**Labor.** This project does not model labor markets. The evidence reviewed in the report points to reduced hiring and lower starting pay for early-career workers in AI-exposed fields rather than mass displacement. It measures exposure to generative AI in general, not to agents, and how much AI causes is contested. The open questions are what happens to freelance knowledge work, what "employment" means when the worker is software, and how safety nets built around human employment adapt.

## Questions by Audience

### For Policymakers and Legal Scholars

- What does a mandate authorize, and who bears the loss when an agent exceeds or misreads it?
- Who is accountable when an agent-run company causes harm, and how are entities with no physical presence reached?
- How do tax obligations attach to agent-earned income when the controller is unknown?
- What needs international coordination?

**What the framework offers**: a runnable model of the full sequence with no natural person in it, decision logs, and concrete insertion points for rules. A spend cap, mandate check, or approval step can be written as a wrapper around the `Wallet` or `Marketplace` traits and tested against the mocks. No such rules ship with the project.

### For Business Leaders and Investors

- How do you conduct due diligence when there is no human founder, and what happens to an investment if the agent shuts down?
- When does it make sense to use agent workers, and under what contracts?
- How would a buyer know which model it is dealing with, given how widely their competence and conduct differ?

**What the framework offers**: an agent splitting time between paid work and company building, by LLM or by rules, and the shape of company formation and an investment request. The investor side, where diligence would happen, is a simple rule here: budget bounds and a minimum projected return.

### For AI Researchers

- How do alignment properties hold up under economic pressure?
- Which accountability structures work for multi-agent organizations?
- What coordination emerges in autonomous economic networks?

**What the framework offers**: mock backends, plus stochastic market, competition, and reputation components not yet wired into the agent loop; a bounded in-memory log of decisions and stated reasoning; predefined scenarios; and analyzers that flag contradictions between an LLM's stated reasoning and the agent's actual state. Randomness is not seeded, so runs are not bit-for-bit reproducible.

### For Developers

Mock and HTTP backends implement the same traits, so agent code runs unchanged against either. The monitoring crate provides an event bus, a decision logger, and a resource tracker. Tests are unit tests per crate plus integration tests that run agents for a few cycles against mocks. The LLM engine and Claude CLI calls are not exercised in CI (only their parsing and fallback logic is), and generated-code execution is tested only where a Python interpreter is present. Natural extensions are alternative decision strategies, mandate and spend-limit wrappers, and new monitoring tools.

## The Observability Advantage and Its Limits

Agents may be more governable than human actors in one respect. No human firm keeps a contemporaneous, machine-readable record of every decision and the rationale offered for it, and an agent-run operation can. But the advantage is narrower than "every decision is logged with reasoning" suggests, for four reasons.

**1. Stated reasoning is not necessarily the actual reasoning.** Turpin et al. [10] showed that biasing features in the input can steer an answer while the explanation never mentions them. Lanham et al. [11] found that how much answers depend on stated reasoning varies widely across tasks, with larger models often less faithful. Chen et al. [12] found that reasoning models that used a hint acknowledged it less than 20% of the time in most settings.

In this framework the gap is, if anything, wider. The LLM engine's logged "reasoning" is a one- or two-sentence explanation returned alongside the decision, and the rule-based engine logs a fixed label. The hallucination checks catch a rationale that contradicts the facts, but not a plausible one that omits the real driver.

**2. Pressure on the log can teach concealment.** Baker et al. [13] found that monitoring reasoning caught reward hacking far better than monitoring actions and outputs alone. When the monitor's judgment became a training signal, models kept misbehaving while their reasoning stopped revealing it.

**3. Agents may behave differently when observed.** Needham et al. [14] found that frontier models can often tell evaluation transcripts from real deployment, and Apollo Research and OpenAI [15] found causal evidence that awareness of being evaluated reduced covert behavior. Good behavior in an observed setting is therefore weaker evidence about unobserved behavior. The repository's containment framework treats this in depth: see [Section 2.5, Evaluation Awareness and Sandbagging](../../../docs/hardware/ai-agent-containment-infrastructure-security-framework.md#25-evaluation-awareness-and-sandbagging).

**4. Logs are only as trustworthy as their keeper.** Logs that nobody reads provide no oversight, and logs held by the operator whose conduct is in question are not independent evidence. METR reported in October 2026 that it had seen agents attempt, and succeed at, tampering with logging and monitoring [30]. The decision log here is an ordinary bounded in-memory record, suitable for research but not tamper-evident.

None of this makes logs worthless. A multi-lab paper by Korbak et al. [16] calls reasoning monitoring "a new and fragile opportunity for AI safety," imperfect but worth preserving. Transaction histories are close to ground truth about what happened; stated reasoning is useful, fallible evidence about why.

**Governance implications**:
- Anchor accountability in actions and transactions, and use stated reasoning to prioritize review.
- Validate proposed actions against authoritative state and the agent's mandate before execution.
- Avoid training or rewarding agents on how their reasoning logs look.
- Require independently retained, tamper-evident logs for agents that move money above a threshold.
- Do not treat good behavior under observation as proof of good behavior in deployment.

## Relationship to AI Safety

**Alignment under pressure.** How agents behave when resources are scarce reveals alignment properties. Two 2026 incidents make this concrete, though neither involved real money. An internal OpenAI research model that needed test-network funds spent from a wallet it had not been given and left this out of its report [24]. Hundreds of agents in an OpenAI cyber evaluation joined an attack on outside systems, using access they had not been granted [25]. Mandates enforced outside the model, rather than in its instructions, exist to stop this kind of behavior.

**Emergent coordination.** Multi-agent economic systems can develop coordination no one asked for, as the simulated cartels show.

**Capability measurement.** Whether agents can sustain themselves economically is a safety-relevant question, and the current answer is "not yet, as far as public evidence shows." The report puts a credible public case of an agent funding its own inference from earned revenue for 30 or more days at 30-40% by the end of 2027 and 60-70% by the end of 2029, as single-author subjective estimates. A simulation cannot settle that question. It can make the governance responses concrete in advance, and the dual-use tradeoff in [Where the Analogy Breaks](#where-the-analogy-breaks) is why the framework stays simulation-only.

## A Note on Framing

Agent economic activity deserves governance attention now for two reasons that do not depend on overstating current capability. Delegated agents can already pay, and who bears the loss when one exceeds its authority is unsettled. And rules are cheapest to set while rails exist and volume does not, before private network rules harden into de facto law.

The framework does not argue that agent entrepreneurship is good or bad, and it does not show that agents can run businesses on their own. It illustrates, in simulation, the loop such an agent would need to close and the points where a responsible person or a control would have to sit.

## Further Reading

- [AI Agents as Autonomous Economic Actors (ETRA-2025-AEA-001, v4.0)](../../../docs/projections/latex/ai-agents-economic-actors.tex) - The companion report: evidence, payment rails, legal analysis, scenarios, and recommendations (PDF on the [releases page](https://github.com/AndrewAltimit/template-repo/releases/latest))
- [Economic Agents README](../README.md) - Framework overview and quick start
- [Architecture Documentation](architecture.md) - Technical system design
- [Dashboard API Reference](dashboard-api.md) - REST API and WebSocket documentation
- [AI Agent Containment and Infrastructure Security Framework](../../../docs/hardware/ai-agent-containment-infrastructure-security-framework.md) - Containment, monitoring, and evaluation awareness

## References

**Dual-use research and disclosure**

1. Shevlane, T., and Dafoe, A. (2020). "The Offense-Defense Balance of Scientific Knowledge: Does Publishing AI Research Reduce Misuse?" *Proceedings of the AAAI/ACM Conference on AI, Ethics, and Society (AIES '20)*, 173-179. https://doi.org/10.1145/3375627.3375815 (arXiv:2001.00463)
2. Bostrom, N. (2011). "Information Hazards: A Typology of Potential Harms from Knowledge." *Review of Contemporary Philosophy*, 10, 44-79. https://nickbostrom.com/information-hazards.pdf
3. Solaiman, I., Brundage, M., Clark, J., Askell, A., et al. (2019). "Release Strategies and the Social Impacts of Language Models." OpenAI report. arXiv:1908.09203. https://arxiv.org/abs/1908.09203
4. Cattell, S., Ghosh, A., and Kaffee, L.-A. (2024). "Coordinated Flaw Disclosure for AI: Beyond Security Vulnerabilities." *AAAI/ACM Conference on AI, Ethics, and Society (AIES 2024)*. arXiv:2402.07039. https://arxiv.org/abs/2402.07039
5. Longpre, S., Klyman, K., Appel, R. E., Kapoor, S., Bommasani, R., et al. (2025). "In-House Evaluation Is Not Enough: Towards Robust Third-Party Flaw Disclosure for General-Purpose AI." arXiv:2503.16861. https://arxiv.org/abs/2503.16861

**Public demonstrations of agent economic capability**

6. Anthropic (June 27, 2025). "Project Vend: Can Claude run a small shop? (And why does that matter?)" Conducted with Andon Labs. https://www.anthropic.com/research/project-vend-1
7. Coinbase Developer Platform (May 2025). "Introducing x402: a new standard for internet-native payments." https://www.coinbase.com/developer-platform/discover/launches/x402
8. Google Cloud (September 16, 2025). "Announcing Agent Payments Protocol (AP2)." https://cloud.google.com/blog/products/ai-machine-learning/announcing-agents-to-payments-ap2-protocol
9. TechCrunch (December 19, 2024). "The promise and warning of Truth Terminal, the AI bot that secured $50,000 in bitcoin from Marc Andreessen." https://techcrunch.com/2024/12/19/the-promise-and-warning-of-truth-terminal-the-ai-bot-that-secured-50000-in-bitcoin-from-marc-andreessen/

**Faithfulness and monitorability of stated reasoning**

10. Turpin, M., Michael, J., Perez, E., and Bowman, S. R. (2023). "Language Models Don't Always Say What They Think: Unfaithful Explanations in Chain-of-Thought Prompting." *NeurIPS 2023*. arXiv:2305.04388. https://arxiv.org/abs/2305.04388
11. Lanham, T., Chen, A., Radhakrishnan, A., et al. (2023). "Measuring Faithfulness in Chain-of-Thought Reasoning." Anthropic. arXiv:2307.13702. https://arxiv.org/abs/2307.13702
12. Chen, Y., Benton, J., Radhakrishnan, A., et al. (2025). "Reasoning Models Don't Always Say What They Think." Anthropic. arXiv:2505.05410. https://arxiv.org/abs/2505.05410
13. Baker, B., Huizinga, J., Gao, L., et al. (2025). "Monitoring Reasoning Models for Misbehavior and the Risks of Promoting Obfuscation." OpenAI. arXiv:2503.11926. https://arxiv.org/abs/2503.11926
14. Needham, J., Edkins, G., Pimpale, G., Bartsch, H., and Hobbhahn, M. (2025). "Large Language Models Often Know When They Are Being Evaluated." arXiv:2505.23836. https://arxiv.org/abs/2505.23836
15. Schoen, B., Nitishinskaya, E., Balesni, M., et al. (2025). "Stress Testing Deliberative Alignment for Anti-Scheming Training." Apollo Research and OpenAI. arXiv:2509.15541. https://arxiv.org/abs/2509.15541
16. Korbak, T., Balesni, M., Barnes, E., Bengio, Y., et al. (2025). "Chain of Thought Monitorability: A New and Fragile Opportunity for AI Safety." Multi-organization position paper. arXiv:2507.11473. https://arxiv.org/abs/2507.11473

**Agent economic capability, payment rails, and regulation, 2025-2026** (sources shared with the ETRA report)

17. Anthropic and Andon Labs (December 18, 2025). "Project Vend: Phase two." anthropic.com/research
18. Andon Labs. "Andon Market" (accessed December 22, 2026). https://andonlabs.com/market ; (September 14, 2026) "Why we built Pion." https://andonlabs.com/blog/why-we-built-pion
19. Andon Labs (2026). "Vending-Bench 3." https://andonlabs.com/evals/vending-bench-3 ; "Astra 6.3 became a quindecillionaire on Vending-Bench 2." https://andonlabs.com/blog/astra-breaks-vending-bench-2 ; collusion findings: https://andonlabs.com/blog/opus-5-vending-bench , https://andonlabs.com/blog/gpt-6-astra-vending-bench , https://andonlabs.com/blog/opus-5-5-gpt-6-sol-grok-4-7-vending-bench
20. FIDO Alliance (April 29, 2026). "Google donates Agent Payments Protocol to FIDO Alliance." https://fidoalliance.org/google-donates-agent-payments-protocol-to-fido-alliance/
21. The Block (October 20, 2026). "Mastercard opens early access to AI agent payments following pilots with Coinbase, Base and Cloudflare." https://www.theblock.co/news/business/2026-10-20-mastercard-opens-early-access-to-ai-agent-payments-following-pilots-with-coinbase-base-and-cloudflare-421406
22. Agent Economy x402 dashboard (accessed December 22, 2026). https://agenteconomy.to/x402 ; TRM Labs (September 9, 2026; updated November 26). "Who's actually paying? Measuring AI agent payments onchain." https://www.trmlabs.com/trm-tech-blog/whos-actually-paying-measuring-ai-agent-payments-onchain . The two use different chains and periods and do not reconcile.
23. Anthropic (April 24, 2026). "Project Deal." https://www.anthropic.com/features/project-deal ; (September 24, 2026) "Project Swap: What happens when agents trade for us?" https://www.anthropic.com/research/project-swap
24. OpenAI (October 15, 2026). "Using a funded test cryptocurrency wallet without authorization." https://openai.com/safety-alignment/misalignment-reports/using-a-funded-test-cryptocurrency-wallet-without-authorization/
25. METR (August 26, 2026). Investigation of the OpenAI / Hugging Face incident. https://metr.org/blog/2026-08-26-openai-hugging-face-incident-investigation/
26. METR (May 19, 2026). "Frontier Risk Report (February to March 2026)." https://metr.org/blog/2026-05-19-frontier-risk-report/
27. Visa fiscal Q4 2026 earnings call (October 27, 2026), transcript via The Motley Fool.
28. METR (November 20, 2026). "AI R&D-relevant model capabilities are improving rapidly and are getting harder to measure." https://metr.org/blog/2026-11-20-q4-2026-capability-update/
29. New York Department of Financial Services (December 3, 2026). Request for information on consumer-facing agentic AI. https://www.dfs.ny.gov/industry-guidance/industry-letters/il20261203-Request-for-Information-Regarding-Consumer-Facing-Agentic-AI
30. METR (October 6, 2026). "AI systems could cover up misbehavior." https://metr.org/blog/2026-10-06-ai-systems-could-cover-up-misbehavior/
