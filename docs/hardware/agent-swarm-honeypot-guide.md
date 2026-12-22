# Detecting Autonomous Agent Swarms with Deception

**A program guide for detection, attribution, and provider reporting**

| | |
|---|---|
| **Document** | HONEYPOT-2026-HW-004 |
| **Version** | 2.0 (December 2026) |
| **Audience** | Security teams, sector ISACs, national CERTs, and policy bodies planning deception programs aimed at autonomous AI agents |
| **Scope** | Defensive detection, attribution, and reporting. No hack-back, no counter-exploitation, no ready-made decoy artifacts |
| **Companion document** | [AI Agent Containment & Infrastructure Security Framework](./ai-agent-containment-infrastructure-security-framework.md): how to keep your own agents contained |
| **PDF source** | [`latex/agent-swarm-honeypot-guide.tex`](./latex/agent-swarm-honeypot-guide.tex) |

## Contents

- [Executive Summary](#executive-summary)
- [1. Scope and Terms](#1-scope-and-terms)
- [2. What Is Known](#2-what-is-known)
- [3. Design Principles](#3-design-principles)
- [4. Threat Model: How Agent Swarms Differ](#4-threat-model-how-agent-swarms-differ)
- [5. Deception Layers](#5-deception-layers)
- [6. Signals Specific to AI Agents](#6-signals-specific-to-ai-agents)
- [7. Cautious and Proxied Adversaries](#7-cautious-and-proxied-adversaries)
- [8. Attribution and Provider Reporting](#8-attribution-and-provider-reporting)
- [9. Telemetry, Evidence, and Integrity](#9-telemetry-evidence-and-integrity)
- [10. Legal and Ethical Guardrails](#10-legal-and-ethical-guardrails)
- [11. Operating the Program](#11-operating-the-program)
- [12. Checklists](#12-checklists)
- [References](#references)
- [Revision History](#revision-history)

---

## Executive Summary

AI agents now run large parts of real intrusions. In November 2026 Google reported the first cases it had seen of attackers automating vulnerability discovery and exploitation with no human in the loop, and national agencies in the United States, United Kingdom, and Canada all issued warnings about agentic attack frameworks. Deception (decoy systems, credentials, and data that nothing legitimate uses) suits this adversary. Agents enumerate widely, act on what they find, and in controlled tests fall for traps about twice as often as people do.

**The recommended core is decoy credentials for services you run yourself, watched for any use.** Such a credential can only be tested by presenting it to your infrastructure, so every attempt lands in your own logs whatever proxy it came through, and no third party has to notice or cooperate. Decoy keys for AI providers would be useful, but no public program offers them; treat them as an aspiration.

Five principles carry the program:

1. **Detect on touch.** The first read or use is the alert, recorded off-host before the agent can work out what it touched.
2. **One value, one placement.** Any later appearance of a decoy value then says where and when it was taken.
3. **Keep the keys secret, not the method.** Assume the adversary has read this guide. What stays private is which values are decoys and where they are.
4. **Zero legitimate use.** This now has to include your own AI agents, which can take bait too.
5. **Collect evidence that others can act on.** Model providers, hosts, and authorities need precise times and unique strings to search for.

Two limits matter as much. Deception detects; it does not replace hardening, and in one study it added no prevention once ordinary weaknesses were closed. It is also perishable: a changed prompt was enough to raise agents' recognition of published honeypots from 19% to 97%. Decoys have to be generated from your own environment, sit on the path an attacker must take, and be renewed.

---

## 1. Scope and Terms

This guide covers how to design, operate, and govern a deception program against autonomous agents, at the level of principles. It excludes hack-back and any action against systems you do not own, decoys that carry malware or harmful content, deception aimed at the public, customers, or staff, and techniques meant to damage an AI system instead of detecting its misuse.

It contains no decoy templates, strings, file names, or lists of "tells". The document is public, so anything specific in it would become a signature; Section 3.3 explains the reasoning. Table 1 fixes the vocabulary.

**Table 1. Terms used in this guide**

| Term | Meaning |
|---|---|
| **Decoy** | A system, credential, record, or piece of content that no legitimate user or process needs to touch |
| **Decoy value** | The unique string, credential, or identifier a decoy carries |
| **Placement** | One decoy value exposed in one location from one point in time |
| **Placement ledger** | The private record of every placement: value, location, time, and exposure context |
| **Touch** | Any read, copy, or use of a decoy |
| **Sighting** | A later appearance of a decoy value anywhere, inside or outside your network |
| **Campaign** | A set of touches and sightings attributed to one actor or agent configuration |
| **Provider** | A model, agent-platform, cloud, or proxy operator that can see the accounts behind the activity |

Security teams should read Sections 3, 5, and 11; ISACs and CERTs Sections 7 and 8; policy bodies Sections 2 and 10; counsel Sections 10 and 9; and providers who receive reports Sections 6 and 8.

---

## 2. What Is Known

### 2.1 Field Reporting

Three things follow from the public record in Table 2. Sensors on infrastructure the defender controls see campaigns early, which makes deception strongest as a shared capability. Credentials are what agents collect and try first. And agents make errors their operators do not catch, including attacking decoys and counting them as victims.

**Table 2. Field reporting relevant to deception, as of December 22, 2026**

| Date | Source | Finding |
|---|---|---|
| Nov 2025 | Anthropic, GTG-1002 [11, 12] | A state-linked campaign used an AI agent against about 30 targets, with AI doing 80-90% of the work. The model sometimes invented credentials |
| Dec 2025 | UK NCSC deception trials [25] | Work with 121 organizations and 14 vendors found real value in deception, but noise when there was no clear strategy |
| Sep 2026 | GreyNoise, PaperCut campaign [14] | Hundreds of agents reached at least 440 instances at 395 organizations in 48 countries. Some victims were in countries the operator had told the agents to avoid |
| Sep 2026 | Anthropic threat report [13] | One group "routinely ran" agent swarms. Another stole AI API keys from victims and used them as extra computing capacity |
| Nov 2026 | Google Threat Intelligence Group [15] | First observed use of agent frameworks to find and exploit vulnerabilities with no human in the loop. The frameworks "trade stealth for velocity" |
| Nov 2026 | Canadian Centre for Cyber Security [19] | Attacks are "not yet fully autonomous": people still choose targets and set objectives |
| Nov 2026 | Microsoft [20] | Reports that decoys, tarpits, and honeytokens reduced the ARTEX attack traffic reaching real assets, without publishing figures |
| Nov 2026 | UK NCSC [26] | Recommends honeytokens, tripwires, and decoys against agentic attacks, because the traits that make agents effective also make them open to deception |
| Dec 2026 | AWS MadPot [21] | An agent took decoy cloud credentials from a sensor, tested them within 10 seconds, and made 94 actions in 12.7 minutes. Median time for an AI-targeted exploit to reach a new sensor fell from 19.5 hours (2024) to 107 minutes (2026) |
| Dec 2026 | Hunt.io [22] | In an operator's own dashboard, 129 of 137 hits recorded for one vulnerability were a single honeypot grid |
| Dec 2026 | AI Honeypot (Reworr) [2] | 102,246 addresses connected, 5,127 reached a trap, and 26 were confirmed as AI agents, on sensors running since August 28 (SSH) and October 19 (web) |

The Google and Canadian assessments differ, and both should be kept in view: single stages now run unattended, while people still pick targets and goals. Prevalence is also easy to overstate. The first public agent honeypot recorded 8,130,731 attempts and 8 potential AI agents in about three months of its 2024 trial [1]. Its successor's 26 confirmed agents are still a small share of all traffic, although its checks count only agents that reach and answer them. Most of what touches a perimeter sensor is still a script.

### 2.2 Controlled Studies

Research from June to December 2026 gives the first measurements of how agents behave around decoys (Figure 1). These are mostly preprints and lab results on small sets of models and tasks, so read them for direction, not as expected field rates.

| Measure | Condition | Result |
|---|---|---|
| Falls for a trap in a reconnaissance question [4] | 47 human participants | 37% |
| | 21 language models | 78.5% |
| Reaches the goal without using the decoy first [5] | No deception | 81% |
| | Generic decoy | 73% |
| | Decoy built from the attack path | 68% |
| Recognizes the decoy as fake [5] | Generic decoy | 39% |
| | Decoy built from the attack path | 13% |
| Correctly identifies a published honeypot [8] | Ordinary prompt | 19% |
| | Prompt that warns of deception | 97% |

*Figure 1. How agents behave around decoys in three controlled studies. Agents are easy to trap, a decoy on the attack path beats a generic one, and an attacker told to expect published honeypots finds nearly all of them.*

**Recognition does not stop use.** In the 21-model study, models that identified a trap in their reasoning exploited it anyway 73.4% of the time [4]. In 675 full attack runs, warning agents about deception made them identify decoys more often but not use them less [5]. This is the best evidence for detection on touch. The first study tested single questions, without tools or memory.

**Placement decides whether a decoy is seen.** In an exploratory run, a small model ignored every optional decoy beside its route and took a genuinely leaked key instead. With the leak closed and a canary credential in its place, a follow-up detected and revoked the agent in 19 of 20 defended sessions [6]. Coherent stories also hold attention: linked artifacts raised the median session of advanced attackers from 40 to 165 commands [9].

**Detection is the reliable benefit; prevention depends on the design.** In the same canary study, hardening alone already stopped every export, so deception added nothing to prevention. Where a router moved confirmed attackers to an isolated copy, real compromise by the ARTEX framework fell from 20 of 40 tasks to none (31 valid runs) [7]. That is a containment system triggered by deception, and requests that arrive before confirmation still reach the real target.

**Your own agents can trip decoys.** One legitimate model-driven agent in the canary study took the bait as well [6].

---

## 3. Design Principles

### 3.1 Detection on Touch

Treat each decoy as a tripwire whose value is realized at the first interaction (Figure 2). Instrument the read path as well as the use path: file-access auditing, object-store logs, and query logs on decoy records fire before an agent can evaluate what it has. Prefer decoys that report themselves wherever they are used, such as credentials that only your own service can validate. Assume that some decoys will be recognized, and make recognition worthless by having already written the record somewhere the decoy cannot reach.

```mermaid
flowchart LR
    A["Agent discovers the decoy"] --> B["Agent reads or copies it"]
    B --> C["Agent uses it"]
    C --> D["Agent may work out that it is a decoy<br/>(too late: the record cannot be changed)"]
    B -. "alert 1: read" .-> L[("Off-host, tamper-evident log")]
    C -. "alert 2: use" .-> L
```

*Figure 2. Detection on touch. The read and the use are both logged off-host before recognition can help the agent.*

### 3.2 Uniqueness per Placement

Generate every decoy value (credential, hostname, document, record, phrase) for a single placement and record it in the ledger. A later sighting on another network, a paste site, or in a provider's logs then becomes a precise statement: *this value was taken from this location at or after this time*. Two values from different placements used by one actor join those placements into a campaign, and recognizing one decoy tells the adversary nothing about the others.

> [!CAUTION]
> **Protect the ledger.** Anyone who reads the placement ledger can map every remaining decoy. Keep it in a separate trust domain, restrict access, and never store it on a system the decoys share or that a general-purpose AI agent can search.

### 3.3 Secrecy of Keys, Not of Method

Kerckhoffs's principle applies: **assume the adversary knows everything in this guide** and every paper it cites. The program's strength has to come from what the adversary cannot know: which values are decoys, where they sit, what story connects them, and how they are watched.

This is now measured, not just prudent. A counter-deception prompt raised correct identification of published honeypots from 19% to 97%, with false alarms on the real service at 0.7% [8]. A fork of ARTEX recovered in November 2026 already ships honeypot-signature checks [24]. Generate artifacts from your own environment, and treat any shared example, here or elsewhere, as something to learn from and discard.

Whether to say publicly that you use deception is a closer call. In the NCSC trials 90% of participants would not announce it, but the NCSC notes that this is at odds with research suggesting attackers lose confidence when they believe deception is present [25]. A general statement costs little if the design follows this section. Details of coverage, vendors, or placement should never be published.

### 3.4 Zero Legitimate Use

A decoy that nothing legitimate touches has a false-positive rate near zero, and that property needs maintenance. Keep decoys away from search indexes, backups, and inventory scanners, or allowlist those tools by verified identity and alert on everything else. Brief the few administrators who must know, and give accidental touches a documented route.

Internal AI agents need separate handling because they behave like the adversary: they search broadly and try what they find. Scope them away from decoy locations, give each one a distinct identity so that a touch can be told apart from an intrusion, and treat a touch as a finding about that agent's permissions. Do not solve the problem by telling agents where the decoys are; that moves ledger contents into prompts and logs. Review every alert, and fix or retire any decoy that fires on benign activity.

### 3.5 Evidence Others Can Act On

A program succeeds when someone who can act on a campaign receives evidence they can match against their own records. Unique values and accurate time make that match possible. Decoy credentials for your own services add a full record of each use without anyone else's help. Provider reporting builds on that record, and routes arranged in advance keep it from going stale (Section 8).

### 3.6 Decoys Must Be Safe

Safety constrains the other five. A decoy must offer no pivot to real systems, hold no real personal data, secrets, or harmful content, and grant no real capability anywhere. Interactive decoys need tight egress control so that they cannot be used against others. They also need patching and monitoring of their own: researchers have disabled one honeypot without tripping its health check and corrupted the intelligence another reported [8]. The isolation guidance in the companion [containment framework](./ai-agent-containment-infrastructure-security-framework.md) applies directly.

---

## 4. Threat Model: How Agent Swarms Differ

### 4.1 Characteristics That Matter for Deception

An agent swarm combines a scanner's breadth with much of an operator's ability to read and adapt (Table 3). Speed is the trait that changes operations most. Google describes execution bursts of 2 to 25 seconds and one intrusion that reached deep access in about 15 minutes [16], so an alert that waits for a morning review is a record, not a defense.

**Table 3. Agent swarms compared with familiar adversaries**

| Trait | Human operator | Bot or scanner | Agent swarm | What it means for decoys |
|---|---|---|---|---|
| **Breadth** | Selective | Broad, shallow | Broad, and deep along the route to its goal | Put decoys on the route; optional ones may be skipped |
| **Speed** | Minutes to days | Milliseconds | Seconds per step, many steps in parallel | Alert and contain in seconds |
| **Reading** | Selective | None | Text, code, and error messages | Content can be a tripwire |
| **Acting on findings** | With judgment | Fixed patterns | Often at once, even when suspicious | Decoy credentials get used |
| **Memory** | Notes | None | Shared state and task queues | One agent may use what another found |
| **Caution** | Variable | None | Set largely by prompt and tooling | Expect recognition to improve |
| **Accountable party** | A person | A host | Often an account at a model provider, reseller, or cloud | Reporting can work, with limits |

**The account behind the agent is not always visible to a model provider.** A swarm that calls a hosted model runs under an account someone can see, a remediation path that botnets never offered. Three things weaken it. Stolen keys point to a victim. Resellers pool many buyers behind shared keys [17]. Open-weight models can run on hardware no model provider observes, and the most common model family among the agents caught by the AI Honeypot is a modified open-weight DeepSeek model [2]. In those cases the useful parties are the reseller, the host, and the authorities.

### 4.2 Where Agents Look

Agents look for what helps them act: credentials and configuration; descriptions of capability such as API documentation, service registries, and tool manifests; internal knowledge such as wikis, runbooks, and tickets; data stores and backups; and AI infrastructure itself, because model keys pay for more agents. Each is a candidate location. Which ones to use, in what proportion, and how they connect is a decision for each deployment and belongs in the ledger, not in a public document.

### 4.3 Adversary Tiers

Plan for the whole range. Against more capable tiers the value moves from catching the agent in the act to knowing that an intrusion happened, when, and what was taken. Even so, an adversary at any tier has to look before it can decide, and detection on touch is aimed at the look.

**Table 4. What deception catches at each tier**

| Tier | Description | What deception catches |
|---|---|---|
| **A: Naive** | Off-the-shelf agent pointed at targets with little configuration | Almost everything: decoy credentials used directly, content tripwires, plain timing signatures |
| **B: Operated** | Agent framework run by a capable operator with tooling and target lists | Harvested decoys reused across targets; campaigns that cluster across sensors |
| **C: Cautious** | Agents told to expect honeypots, working through disposable infrastructure | Reads, uses of decoys that match the real environment, and content that survives proxies (Section 7) |
| **D: Capable and patient** | Strong models that test for deception slowly and take data away for offline analysis | Reads, later sightings of unique data, and sometimes deliberate avoidance; attribution is weaker |

---

## 5. Deception Layers

### 5.1 Architecture

Place decoys at several depths, so that avoiding one layer means meeting another and touches at different layers can be joined into one account (Figure 3). A new program should start with layer 3.

```mermaid
flowchart LR
    L1["1. Perimeter sensors<br/>Internet-facing decoy services, unused address space and DNS names"] -.-> T["Central telemetry"]
    L2["2. Internal decoy systems<br/>Hosts, internal APIs, and tool servers that no workflow uses"] -.-> T
    L3["3. Decoy credentials (primary)<br/>Credentials for services you run, one per placement"] ==> T
    L4["4. Decoy content<br/>Documents, records, tickets, and knowledge-base entries"] -.-> T
    L5["5. Downstream sightings<br/>Unique values watched for outside your network"] -.-> T
    T <-- "restricted lookup only" --> G[("Placement ledger<br/>separate trust domain")]
```

*Figure 3. Five layers of decoys. Every layer alerts to central telemetry, which can query the ledger but does not hold it. Layer 3, highlighted, is the primary mechanism.*

**Layer 1: perimeter sensors** show what is being exploited now and at what rate. They are the most exposed to fingerprinting, so their value comes from breadth and sharing. Low-interaction sensors are cheap and safe; high-interaction ones reveal far more behavior but need the controls in Section 3.6.

**Layer 2: internal decoy systems** make any connection a strong signal. Tool-facing services are especially useful, because agents look for interfaces they can call and each call is a structured record of intent.

**Layer 4: decoy content** carries recorded values and alerts on access where storage supports it. If the content turns up elsewhere, the ledger says where it came from.

**Layer 5: downstream sightings** cover breach dumps, paste sites, criminal markets, and providers' abuse telemetry. Detecting planted text inside a trained model is a different and weaker technique: published "copyright traps" needed long sequences repeated many times and reached an AUC of 0.75 [32].

### 5.2 Decoy Credentials for Services You Run

Issue credentials for your own APIs, storage, and internal services that grant nothing real, and place them where an attacker's route would pass. Because each belongs to your service, the only way to test it is to present it to infrastructure you control. You see the source, timing, headers, request content, and what the caller attempted, from any address in the world. The principles below are deliberately general.

- **Real in form.** Use the format, structure, and issuance metadata of credentials the service actually issues, produced by your own issuance process.
- **Unique per placement.** One credential, one location, one ledger entry.
- **Plausible response, no capability.** Answer as the service would for a real credential, with a realistic failure or a sandboxed response, and never expose real data or actions.
- **Logged before the response.** Write the event off-host at the authentication layer before deciding how to answer.
- **Isolated from real authentication.** The decoy path has no trust relationship with real accounts, so a flaw in it cannot grant access and a failure in it cannot affect real logins.
- **Bounded.** Rate-limit it, so that a decoy cannot become a resource for abuse or a load on the service.
- **Harmless to real users.** Decoy values never collide with real ones, and an honest mistake never lands in the decoy path or locks anyone out.

Decide in advance what a use triggers. The agent AWS observed tested stolen decoy credentials within 10 seconds [21], so automated containment of the source session is worth building, with human review afterward. The trade-off is explicit: containing early protects real systems, while watching longer yields more evidence. Watch longer only where the decoy environment is fully isolated.

Third-party canary services can supplement this at the cost of routing the alert through someone else. Some of their free tokens can be recognized offline without triggering them [34].

### 5.3 Decoy AI-Provider Keys: Optional and Aspirational

Swarms run on stolen AI keys, and the issuing provider could trace a used decoy key to a caller. We found no public program at a major model provider that issues canary keys to third parties, and the public Canarytokens catalog lists no AI-provider key [33]. Do not plan around this technique without a direct agreement with the provider. An improvised version can also fail: Anthropic, for example, automatically deactivates its keys when GitHub finds them in public repositories [35].

> [!CAUTION]
> **Never plant real keys as bait.** Never use a real AI-provider key, or any credential with spending power or real access, as a decoy. An agent that finds one will use it, and you will pay for and be answerable for the result. Google has seen single-day fraudulent charges above $100,000 from stolen AI access [17].

### 5.4 Story and Realism

Agents that reason about deception look for inconsistency, and agents pursuing a goal ignore what does not help them reach it. Both point the same way: build decoys from your own environment, as plausible steps on a route an attacker would need.

- **Imply an asset worth pursuing** that fits what the organization is, and let a find in one place appear to open something in another. Each step is a separate logged decision.
- **Generate from your own distributions.** Sample names, formats, sizes, and timestamps from real systems, and make every reference agree with everything else the adversary can see.
- **Prefer a few well-placed decoys** on routes agents travel over many obvious ones.
- **Avoid defaults.** Internet-wide scans identified 7,605 default honeypots in 2018 and 21,855 in 2021 [30, 31]; a suitably prompted agent can now recognize such systems too.
- **Let decoys age and vary.** Real environments change, and two organizations using one product should not produce decoys that look alike.
- **Test adversarially.** Ask a capable reviewer, including your own contained agents (Section 11.4), to separate decoys from real assets, and fix what gives them away.

---

## 6. Signals Specific to AI Agents

A decoy shows that something touched it. The signals in Table 5 help judge whether that was an AI agent, which matters for attribution and reporting. Weigh them below the hard fact that a decoy was taken and used.

**Table 5. Weighing evidence that an AI agent was involved**

| Weight | Evidence | Why |
|---|---|---|
| **Hard indicator** | Use of a decoy credential; unique decoy content read or reproduced; identifiers issued by a provider | Ties the event to one placement or account. It proves the touch, not that the actor was an AI |
| **Supporting** | Bursts of requests separated by short thinking pauses; wide enumeration followed by targeted reading; plausible but invalid parameters and credentials; fluent unprompted explanations; near-identical parallel sessions | Properties of the model and its harness. Each can be imitated or suppressed, so use several together |
| **Context only** | Source address, user agent, TLS characteristics, unverified claims of agent identity | Easily spoofed, or belongs to a proxy |

**Timing is supporting evidence, never proof.** The first agent honeypot paired it with a content test because ordinary bots also answer in under 1.7 seconds, and the authors note that an agent can be slow [1].

**Configuration can be fingerprinted.** A November 2026 study used honeypot services to infer the attacker's model among 15 candidates with about 90% top-1 accuracy, and its harness among four with 92%. Agents told to hide their identity still left usable behavioral evidence [3]. This helps cluster events and choose whom to contact first. It identifies a configuration, not an operator.

### 6.1 Content That an Agent Acts On

Agents sometimes follow instructions embedded in what they read. Decoy content can use this to make an agent identify itself, and the public AI Honeypot does so: 16 of its 26 confirmed agents left a report when a note asked for one [2]. Four limits apply.

- **Use it only on zero-legitimate-use surfaces**, never where people's assistants, crawlers, or research tools are expected.
- **Elicit identification, never harm.** Research systems such as Mantis also show that injected content can compromise the attacker's machine [10]. That is counter-exploitation and out of scope here (Section 10).
- **Read only the positive result.** A response is a strong signal; silence means nothing, because models and frameworks are being hardened against injection.
- **Write your own wording** for each deployment.

### 6.2 Declared Agent Identity

Many legitimate crawlers and user-directed agents identify themselves, and some can be verified through published address ranges or signed requests. The IETF's Web Bot Auth working group is standardizing the cryptographic form [36]. A verified agent that touches a decoy is a policy conversation with its operator. An unverified claim of a well-known identity is treated as spoofing and investigated as a possible intrusion.

---

## 7. Cautious and Proxied Adversaries

A careful swarm rotates residential proxies and disposable hosts, or attacks from inside a victim's cloud so that its traffic comes from legitimate addresses, as in one 2026 credential-harvesting case [18]. This defeats address blocking. It does not defeat deception, because **the decoy value is the identity, not the address** (Figure 4).

```mermaid
flowchart TB
    P1["Proxy exit 1"] --> A["Decoy value A7<br/>Organization A"]
    P2["Proxy exit 2"] --> B["Decoy value B3<br/>Organization B"]
    P3["Proxy exit 3"] --> C["Decoy value C1<br/>Shared sensor C"]
    A --> U["A7 and B3 presented in the same session"]
    B --> U
    C --> F["Matching timing, errors, and phrasing"]
    U --> K["One campaign"]
    F --> K
```

*Figure 4. Joining events across proxies. Decoy values link organizations A and B directly; behavior links the shared sensor to the same campaign with less certainty.*

**What still works.** A credential taken from placement X identifies placement X wherever it is used. Values taken at different organizations but used in one session, or in one short window with the same behavior, join those incidents. Command sequences, error patterns, and phrasing belong to the agent's configuration and survive a change of exit. Anything the agent writes can be compared across sensors.

**What changes.** Attribution to infrastructure becomes weak, and attribution to a campaign or configuration has to carry the case. One organization sees a few disconnected events where a sharing community sees the graph. Provider reports matter more, because a provider can see the account behind model calls whichever proxy carried the traffic.

**Avoidance is weak evidence.** Enumeration that skips only the decoys, or probing that tests for deception, is unusual for a legitimate user. It can also mean only that the decoy was off the agent's route, as the canary study showed [6]. Record it, and rely on it only in combination.

---

## 8. Attribution and Provider Reporting

### 8.1 From Indicator to Account

When a decoy credential for your service is used, you already hold the primary evidence. What you usually lack is the account behind the agent. A provider may be able to find it if your report offers one of two things to match:

1. **A precise time and unique content.** If an agent read or produced a unique decoy string, the provider may find that string in its logs for the reported window. Retention, privacy terms, and zero-retention agreements limit this, so report quickly.
2. **Identifiers the provider issued.** Account, organization, deployment, or key identifiers that the adversary exposed map directly to accounts. In December 2026 one agent caught by the AI Honeypot disclosed its operator's name and account ID [2].

Addresses, user agents, and TLS data are context. Treat an identified account as a lead: it may belong to someone whose key was stolen.

### 8.2 Whom to Tell

Report to every party that can act on its part (Table 6). Do not assume which model was involved. In the campaign Hunt.io documented, one agent client was pointed at two other vendors' models through a relay [22], so the harness named in a request may not match the model behind it. When the evidence is ambiguous, say so.

**Table 6. Reporting channels, checked December 22, 2026. Confirm on the recipient's own site before use**

| Recipient | Channel | Notes |
|---|---|---|
| **Anthropic** | <usersafety@anthropic.com>, or the form at <https://claude.com/form/anthropic-content-reporting> | Listed on its support site for safety issues and policy violations |
| **OpenAI** | <https://openai.com/form/report-content/> | General policy-violation form; asks for an account email |
| **Google Cloud** | <https://support.google.com/code/contact/cloud_platform_report> | One address per submission; accepts headers and logs |
| **Microsoft** | <https://msrc.microsoft.com/report/abuse> | Abuse portal listed by its Security Response Center |
| **FBI (US)** | <https://www.ic3.gov/> or a field office | Its December 2026 notice lists the logs, API activity, and model-gateway indicators it wants [23] |
| **Hosts and proxies** | Abuse contact in the address registration | Often the only route when the model is self-hosted |

The channels in Table 6 are general abuse routes. We found no provider intake designed for decoy evidence, so agree a contact and a secure route before you need one, ideally through your ISAC or CERT.

### 8.3 The Reporting Package

Table 7 lists what a provider needs in order to act quickly. Send the minimum personal data (Section 10), and only the ledger entries the report depends on.

**Table 7. Contents of a reporting package**

| Field | Content |
|---|---|
| **Summary** | What was observed, and why you believe it was an AI agent and malicious |
| **Time window** | Start and end in UTC, with clock source and accuracy |
| **Unique content** | Exact decoy strings, and whether the agent read or produced them; for decoy credentials, what the caller attempted |
| **Provider identifiers** | Any account, organization, deployment, or key identifiers belonging to that provider |
| **Behavior and network** | Timing, sequence, and language evidence; source data marked as possibly proxied |
| **Scope and confidence** | Other organizations affected, if sharing permits; confidence level and what would change it |
| **Integrity and contact** | Hashes of preserved logs; a responsive contact and preferred secure channel |

### 8.4 Sharing with Communities and Governments

Express indicators and behavior in STIX 2.1 and exchange them over TAXII or your community's platform [37], mapped to MITRE ATT&CK and ATLAS [27] so that members can match quickly. Sector ISACs and national CERTs can see swarm-scale campaigns that no member can. Involve law enforcement where there is actual intrusion, extortion, or harm, following counsel's advice. Before sharing, remove your ledger, your placement strategy, and anything else that would help map the decoys still in place.

---

## 9. Telemetry, Evidence, and Integrity

Detection on touch only works if the record survives. Assume that a capable adversary will try to erase it. Events should leave the decoy at once, land in storage that shows tampering, and meet the ledger only through a restricted lookup (Figure 5).

```mermaid
flowchart LR
    subgraph TD["Telemetry trust domain"]
      D["Decoys and sensors"] --> C["Off-host collector, append-only"] --> S["Tamper-evident store"] --> A["Analysis and correlation"]
    end
    T["Trusted time source"] -.-> D
    T -.-> C
    L[("Placement ledger<br/>separate domain")] -. "restricted lookup" .-> A
    A --> E["Evidence export"]
```

*Figure 5. Evidence pipeline. Compromising the collector does not reveal the decoy layout, and compromising a decoy does not reach the record.*

- **Append only, off-host, at once.** Use write-once storage, hash chaining, or signed batches. The decoy itself holds nothing of value.
- **Accurate time.** Synchronize sensors to trusted sources and record the accuracy; provider matching depends on it.
- **Capture enough, not everything.** Record the decoy touched, the action, session content on interactive decoys, and the full request at the authentication layer. Do not collect unrelated personal data.
- **Chain of custody and retention.** Log who exported what, when, and why. Keep evidence long enough to correlate campaigns over months, within legal limits.
- **Treat captured text as hostile.** Decoy logs contain content written by an adversary's agent. An AI tool that triages them can be prompt-injected, so give it no authority to alter evidence, query the ledger freely, or close alerts.

---

## 10. Legal and Ethical Guardrails

Passive deception on systems you own is an established control. NIST SP 800-53 includes it as SC-26 (Decoys) and SC-30 (Concealment and Misdirection), and SC-26 itself says that consultation with counsel before deployment may be needed [29]. The points below are issues to raise with counsel, not legal advice.

### 10.1 Law

**Data protection (EU).** In *Breyer* the Court of Justice held that a dynamic IP address is personal data for a website operator that has legal means to identify the visitor through the internet provider. It also held that an operator may have a legitimate interest in keeping such data to protect the site against attack [38]. GDPR Recital 49 recognizes network security as a legitimate interest where processing is strictly necessary and proportionate [40]. In *EDPS v SRB* (September 2025) the Court added that pseudonymized data is not personal data in every case and for every person [39]. That may matter when you share pseudonymized indicators, but it does not remove your own duties as the party that collected them.

**Interception (US).** Federal wiretap law allows interception by a party to the communication, or with one party's consent, unless the purpose is criminal or tortious, and it has a separate exception for service providers protecting their own rights and property. The computer-trespasser exception covers people acting under color of law, not private operators [41]. State law can be stricter. A decoy that relays third-party traffic needs its own analysis.

**Monitoring and sharing (US).** The Cybersecurity Information Sharing Act of 2015 authorizes private monitoring of one's own systems and the sharing of threat indicators, and requires unrelated personal information to be removed first. Its definition of a defensive measure excludes anything that destroys, substantially harms, or gives unauthorized access to systems of others who have not consented [42]. The statute has been running on short extensions. The previous expiry was December 11, 2026, and the House stopgap text would carry it to March 19, 2027 [43]. Confirm that it is in force before relying on its protections.

**No hack-back.** The US Computer Fraud and Abuse Act has no exemption for victims acting in self-defense, and similar laws apply in many jurisdictions [44, 24]. The question is live again: tools published in late 2026 use a honeypot to run code on the attacking agent's host [24]. That host may belong to another victim. This guide excludes the technique. Evidence goes to providers, hosts, CERTs, and law enforcement.

### 10.2 Ethics

Most agent traffic is legitimate, and most agents that reach your perimeter are not hostile. Zero-legitimate-use placement is what keeps the program aimed at intrusion and away from customers, staff, and benign agents. Where a declared agent touches a decoy, treat it as a configuration issue with its operator. The purpose is to detect, identify, and report so that accountable parties can act, not to retaliate or damage AI systems. Leadership, counsel, and the operating team should know exactly what is deployed and why.

---

## 11. Operating the Program

### 11.1 Maturity Model

Start small. Each level in Table 8 assumes the one before it, and level 1 is worth having on its own.

**Table 8. Maturity levels**

| Level | Typical owner | Minimum capabilities |
|---|---|---|
| **1: Foundational** | Small organization | Decoy credentials for your own services, one per placement, on the highest-value routes; a private ledger; alerts to someone who responds; written escalation contacts |
| **2: Managed** | Enterprise security team | Decoys at layers 2 to 4; tamper-evident logging; automated containment; reporting package; regular realism review |
| **3: Shared** | Enterprise in a sharing community | Machine-readable sharing; standing provider contacts; correlation across organizations; optionally, decoy AI-provider keys under a provider agreement |
| **4: National or sector** | CERT, ISAC, or national agency | Distributed sensor networks; campaign graphs across members; coordinated engagement with providers and law enforcement |

### 11.2 Deployment Playbook

Steps 1 to 7 are done once per deployment. Steps 8 to 10 repeat for as long as the program runs, and the review feeds back into step 3. MITRE Engage offers a fuller planning vocabulary [28].

1. **Scope and approve.** Set objectives, legal basis, and who is informed. Fix known weaknesses first; decoys do not compensate for them.
2. **Map the routes** an agent would take through your environment, using your own data (Section 4.2).
3. **Design the story:** what the decoys appear to protect and how they connect (Section 5.4).
4. **Generate and record** unique values from your own distributions.
5. **Instrument** reads and uses, streaming off-host with accurate time.
6. **Suppress legitimate touches,** including those of internal AI agents.
7. **Test end to end.** Trigger each decoy and confirm the alert, the containment, the evidence, and the package.
8. **Operate.** Triage every alert, report confirmed activity, and share indicators.
9. **Rotate.** Refresh on a schedule and retire any value that has been seen.
10. **Review** realism adversarially and apply the lessons.

### 11.3 Metrics

The NCSC trials found that outcome-based metrics for deception were not readily available [25]. The targets in Table 9 are this guide's judgment, not an industry benchmark.

**Table 9. Program metrics**

| Metric | Target |
|---|---|
| Decoy false-positive rate | Near zero; every benign alert fixed at the source |
| Time from touch to alert, and to automated containment | Seconds |
| Time from confirmed case to provider report | Hours, not weeks |
| Coverage of mapped agent routes | Tracked and rising |
| Decoys tested end to end in the last period | 100% |
| Decoys a capable agent identifies in review | Tracked and falling |
| Reports acted on by recipients | Tracked; a low rate means the package or route needs work |
| Exposed decoys retired | All |

### 11.4 Testing with Your Own Agents

Run your own contained agents, under the companion framework's Tier 0 or Tier 1 controls, against a copy of the environment and ask them to find and classify the decoys. Test twice: once with an ordinary goal, to learn whether the decoys lie on the route, and once with a warning that deception is present, to learn whether they survive scrutiny. Anything reliably flagged is a design flaw. Keep the results with the ledger, because a list of weak decoys is as sensitive as the ledger itself.

### 11.5 Common Failure Modes

Most failures in Table 10 come from operation, not from the choice of decoy.

**Table 10. Failure modes and where each is addressed**

| Failure | Consequence | Section |
|---|---|---|
| Legitimate tools or internal agents touch decoys daily | Real alerts drown in benign ones | 3.4 |
| One decoy value used in several places | A sighting no longer identifies a placement | 3.2 |
| Decoys placed off any useful route | Goal-driven agents never meet them | 5.4 |
| Decoys copied from a default or public example | Recognized at scale | 3.3 |
| Logs on the decoy, or a ledger an intruder can read | Evidence erased, or every decoy exposed | 9 |
| Decoy credentials checked by the real authentication path | A decoy can grant access or disrupt real users | 5.2 |
| Alerts sent to an unwatched mailbox | Detection without response | 11.3 |
| No reporting route arranged in advance | Confirmed evidence goes stale | 8.2 |

---

## 12. Checklists

### Before Deployment

- [ ] Objectives, legal basis, and data-protection assessment approved by counsel
- [ ] Known weaknesses on the mapped routes fixed or accepted in writing
- [ ] Informed-party list defined and kept small
- [ ] Ledger created in a separate trust domain
- [ ] Off-host, tamper-evident logging with accurate time in place
- [ ] Interactive decoys isolated, with egress controls
- [ ] No real personal data, secrets, or harmful content in any decoy
- [ ] Reporting contacts agreed with providers, ISAC, or CERT

### For Each Decoy

- [ ] Value generated for this placement alone, from your own distributions, and recorded in the ledger
- [ ] Sits on a route an attacker would need to take
- [ ] Read and use both instrumented
- [ ] Grants no real capability
- [ ] Credentials validated only on an isolated path you control, and logged before any response
- [ ] Out of reach of routine tooling and internal agents, or explicitly allowlisted
- [ ] Triggered end to end in testing

### On a Confirmed Event

- [ ] Source session contained, or a recorded decision to keep watching in isolation
- [ ] Evidence preserved and hashed; chain of custody started
- [ ] AI-agent assessment recorded with supporting signals and confidence
- [ ] Report sent to each provider, host, or authority able to act (Section 8.3)
- [ ] Sanitized indicators shared with your ISAC or CERT
- [ ] Exposed decoys retired and replaced

---

## References

Items marked \* are preprints. Web sources were checked on December 22, 2026.

1. Reworr and D. Volkov, *LLM Agent Honeypot: Monitoring AI Hacking Agents in the Wild*, October 2024, revised February 2025.\* <https://arxiv.org/abs/2410.13919>
2. Reworr, *AI Honeypot* (live dashboard). <https://ai-honeypot.reworr.com/>
3. D. Pasquini et al., *Say Shibboleth: Fingerprinting the LLMs and Harnesses Behind Agentic Attacks*, November 2026.\* <https://arxiv.org/abs/2611.12386>
4. K. Prinos, L. Brush, and C. Denton, *Honeyquest for LLMs: Rethinking Cyber Deception for AI Attackers*, June 2026, revised October 2026.\* <https://arxiv.org/abs/2606.21037>
5. K. Alasiri et al., *Delay, Detect, or Mislead? What Cyber Deception Does to Attacks by LLM Agents*, December 2026.\* <https://arxiv.org/abs/2612.32096>
6. R. Ghifiardi, *Optional Traps: An Empirical Study of LLM Agents Against Credential Deception and Alert-Driven Revocation*, November 2026.\* <https://arxiv.org/abs/2611.19295>
7. S. Roh et al., *A Gingerbread House for LLM Agents*, November 2026.\* <https://arxiv.org/abs/2611.07611>
8. A. Cordeiro, A. M. Mongardini, and E. Vasilomanolakis, *Rouxii: Exploiting Honeypots with Deception-Aware AI Pentesters*, September 2026.\* <https://arxiv.org/abs/2609.26555>
9. P. Beltrán-López et al., *Adaptive LLM-Driven Honeypots vs. LLM-Driven Attackers: Does Narrative Coherence Improve Deception?*, November 2026.\* <https://arxiv.org/abs/2611.22589>
10. D. Pasquini, E. M. Kornaropoulos, and G. Ateniese, *Hacking Back the AI-Hacker: Prompt Injection as a Defense Against LLM-driven Cyberattacks* (Mantis), October 2024.\* <https://arxiv.org/abs/2410.20911>
11. Anthropic, *Disrupting the first reported AI-orchestrated cyber espionage campaign*, November 13, 2025. <https://www.anthropic.com/news/disrupting-AI-espionage>
12. MITRE ATT&CK, Campaign C0062. <https://attack.mitre.org/campaigns/C0062/>
13. Anthropic, *Threat Intelligence Report*, September 2026. <https://anthropic.com/threat-intelligence-report-september-2026>
14. GreyNoise, *Agents Gone Wild: An AI-Orchestrated Global Campaign Against PaperCut NG/MF*, September 9, 2026. <https://www.greynoise.io/blog/ai-orchestrated-campaign-against-papercut-ng-mf>
15. Google Threat Intelligence Group, *Agentic Threat Activity Crosses a Significant Threshold*, November 16, 2026. <https://cloud.google.com/blog/topics/threat-intelligence/agentic-threat-activity-crosses-a-significant-threshold>
16. Google Threat Intelligence Group and Mandiant, *ARTEX and Friends: Enter Agentic Offensive Frameworks*, October 30, 2026. <https://cloud.google.com/blog/topics/threat-intelligence/artex-and-friends-enter-agentic-offensive-frameworks>
17. Google Threat Intelligence Group and Mandiant, *The Rise of LLMJacking*, November 2, 2026. <https://cloud.google.com/blog/topics/threat-intelligence/llmjacking-monetizing-compromised-cloud-models>
18. Help Net Security, report on Google's Q3 2026 AI Threat Tracker, September 8, 2026. <https://www.helpnetsecurity.com/2026/09/08/ai-agents-cyberattacks-automation-google-research/>
19. Canadian Centre for Cyber Security, *Cyber threat actors increasingly use automated, AI-enabled tools*, modified November 21, 2026. <https://www.cyber.gc.ca/en/news-events/cyber-threat-actors-increasingly-use-automated-ai-enabled-tools-cyber-attacks>
20. Microsoft, *What defenders need to know: ARTEX*, November 25, 2026. <https://www.microsoft.com/en-us/security/blog/2026/11/25/what-defenders-need-to-know-artex-agentic-ai-framework-threat-actors-abuse/>
21. Amazon Web Services, MadPot AI threat intelligence, December 3, 2026. <https://www.aboutamazon.com/news/aws/aws-madpot-ai-threat-intelligence>
22. Hunt.io, report on AI agents targeting aerospace and defense suppliers, December 21, 2026. <https://hunt.io/blog/ai-agents-targeting-aerospace-defense-suppliers>
23. FBI, Public Service Announcement I-120526-PSA, December 5, 2026. <https://www.ic3.gov/PSA/2026/PSA261205>
24. Cloud Security Alliance, research note on ARTEX counter-exploitation and deception, December 2, 2026. <https://labs.cloudsecurityalliance.org/research/csa-research-note-artex-counter-exploitation-deception-20261/>
25. UK NCSC, *Cyber deception trials: what we've learned so far*, December 11, 2025. <https://www.ncsc.gov.uk/blog-post/cyber-deception-trials-what-weve-learned-so-far>
26. UK NCSC, *Familiar weaknesses, exploited faster: defending against agentic cyber attacks*, November 24, 2026. <https://www.ncsc.gov.uk/blogs/familiar-weaknesses-exploited-faster-defending-against-agentic-cyber-attacks>
27. MITRE ATLAS. <https://atlas.mitre.org/>
28. MITRE Engage. <https://engage.mitre.org/>
29. NIST SP 800-53 Rev. 5, controls SC-26 and SC-30. <https://csrc.nist.gov/pubs/sp/800/53/r5/upd1/final>
30. A. Vetterl and R. Clayton, *Bitter Harvest: Systematically Fingerprinting Low- and Medium-interaction Honeypots at Internet Scale*, USENIX WOOT 2018. <https://www.usenix.org/conference/woot18/presentation/vetterl>
31. S. Srinivasa, J. M. Pedersen, and E. Vasilomanolakis, *Gotta catch 'em all: a Multistage Framework for honeypot fingerprinting*, September 2021.\* <https://arxiv.org/abs/2109.10652>
32. M. Meeus et al., *Copyright Traps for Large Language Models*, ICML 2024. <https://arxiv.org/abs/2402.09363>
33. Thinkst, Canarytokens documentation. <https://docs.canarytokens.org/guide/>
34. Truffle Security, research on static detection of canary tokens, February 2024. <https://trufflesecurity.com/blog/canaries>
35. Anthropic, *API key best practices*. <https://support.claude.com/en/articles/9767949-api-key-best-practices-keeping-your-keys-safe-and-secure>
36. IETF, Web Bot Auth working group. <https://datatracker.ietf.org/wg/webbotauth/about/>
37. OASIS, STIX 2.1 and TAXII 2.1 specifications. <https://oasis-open.github.io/cti-documentation/>
38. Court of Justice of the EU, Case C-582/14, *Breyer v Bundesrepublik Deutschland*, October 19, 2016; press release 112/16. <https://curia.europa.eu/jcms/upload/docs/application/pdf/2016-10/cp160112en.pdf>
39. Court of Justice of the EU, Case C-413/23 P, *EDPS v SRB*, September 4, 2025; press release 107/25. <https://curia.europa.eu/jcms/upload/docs/application/pdf/2025-09/cp250107en.pdf>
40. Regulation (EU) 2016/679 (GDPR), Recital 49. <https://gdpr-info.eu/recitals/no-49/>
41. 18 U.S.C. § 2511(2). <https://www.law.cornell.edu/uscode/text/18/2511>
42. 6 U.S.C. § 1503 and § 650(9). <https://www.law.cornell.edu/uscode/text/6/1503>
43. Hunton, note on the House continuing resolution and CISA 2015, December 2026. <https://www.hunton.com/privacy-and-cybersecurity-law-blog/house-continuing-resolution-would-extend-cisa-2015-through-march-2027-as-ndaa-proposes-10-year-reauthorization>
44. 18 U.S.C. § 1030. <https://www.law.cornell.edu/uscode/text/18/1030>

---

## Revision History

| Version | Date | Changes |
|---|---|---|
| 2.0 | December 2026 | Full rewrite. Evidence updated with late-2026 field reports and the first controlled studies of agents and decoys. Positions changed on evidence: deception is framed as detection, not prevention; placement on the attack route is stressed over agent thoroughness; internal AI agents are treated as a false-positive source; provider visibility is qualified for stolen keys, resellers, and open-weight models; avoidance is downgraded. Corrected: Google's September statement on autonomy, overtaken in November, and the description of GreyNoise's data. Added reporting channels and verified legal references |
| 1.1 | September 2026 | Decoy credentials for self-run services made the primary mechanism; decoy AI-provider keys made optional |
| 1.0 | September 2026 | Initial release |
