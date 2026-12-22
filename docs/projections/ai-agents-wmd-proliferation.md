# AI Agents and WMD Proliferation Risk

**A Policy Research Document on Defensive Preparedness**

| | |
|---|---|
| **Document ID** | ETRA-2026-WMD-001 |
| **Version** | 4.0 (December 2026) |
| **Time horizon** | 2026-2030 |
| **Snapshot date** | 22 December 2026 |
| **License** | MIT / Unlicense |

## Executive Summary

AI has begun to erode the scarcest input to a chemical or biological weapon, which is expertise, while the material and practical barriers that defeated most historical programs still stand. Two events in the last quarter of 2026 set the current position. On 21 December, Anthropic judged that Claude Opus 5.6, without its safeguards, crosses the company's threshold for *novel* chemical and biological weapons (CB-2), the first such public determination this report has found **[O]**[^1]. On 5 November, the United States replaced voluntary self-attestation with a national policy requiring federally funded buyers to use suppliers whose synthesis screening is independently verified **[O]**[^2]. Capability moved, and so did the control that matters most.

**Key findings**

1. **AI upgrades actors who already have partial capability; it does not turn novices into weapons builders** **[E]**. A randomized wet-laboratory trial with 153 participants found no significant gain in novices' completion of a full workflow **[O]**[^3]. The CB-2 determination concerns well-resourced teams.
2. **Biological weapons remain the highest-risk category** **[E]**, because development is knowledge-intensive and its physical barriers are weakening. Nuclear weapons remain the best protected, because no model can supply fissile material.
3. **Safeguards now carry the weight that limited capability used to carry** **[O/E]**. They work only where a model is served and monitored. They do not survive the release or theft of model weights.
4. **Synthesis screening is becoming a maintained control in the United States** **[O]**, with a standards body, adversarial testing, and a schedule through October 2027. It binds recipients of federal funds, not every buyer, and it has not yet been implemented.
5. **The best-documented misuse is dual-use research by institution-linked users evading access rules, not terrorist plotting** **[O]**[^4]. This revision corrects how version 3.0 read that evidence.
6. **Frequent, mostly failed attempts are more likely than mass-casualty success** **[S]**, and attacks on existing facilities may be a nearer risk than synthesis **[E]**.

**Scenario priors to 2030.** Two of six moved. High-frequency attempts returned to 25-30% (from 30-35%), and state program acceleration rose to 15-25% (from 10-20%). Mass-casualty success is held at 8-12%, with explicit upward pressure and stated conditions for raising it (Section 18) **[S]**.

**Priority actions.** (1) Implement the national screening policy on schedule and extend it by statute to all buyers and suppliers. (2) Name a coordinator for disclosure of screening and safeguard weaknesses. (3) Require independent evaluation of capability claims and of safeguards before release. (4) Tier automated laboratories by what they could do, not by what customers ask. (5) Adopt the Biological Weapons Convention (BWC) institutional package in July 2027. (6) Fund detection, countermeasures, and attribution, which pay off whichever forecast is right.

## About This Report

This is independent, single-author policy research. It is not affiliated with or endorsed by any government, think tank, or institution; "ETRA" is a document convention, not an organization. It covers 2026 to 2030 and reflects public sources as of **22 December 2026**. It rests on published work only: no interviews, elicitation, red-team exercises, or classified or proprietary data. Drafting was assisted by AI, including a model made by Anthropic, whose assessments and lobbying positions are discussed here; readers should weigh those passages accordingly. Technical detail that could enable harm is deliberately omitted.

**Epistemic markers.** **[O]** marks claims documented in open sources. **[E]** marks the author's inference from theory and partial evidence. **[S]** marks projection, and is the default for forward-looking statements and probabilities. Unmarked text is framing. The conventions and the calibration policy are set out in the [ETRA Shared Methodology](./methodology.md).

**What this report does not claim.** It does not claim that a wave of WMD attacks is imminent, that novices can build such weapons, that AI is the dominant driver of proliferation (geopolitics and state programs are), that restriction alone works, or that its probabilities are more than unscored subjective priors.

**Where to start.** Policymakers: Sections 3, 17, and 18. Biosecurity specialists: Sections 7 and 15. AI safety researchers: Sections 2 to 4 and 14. Security practitioners: Sections 11 to 13 and 20.

## Contents

- [Executive Summary](#executive-summary)
- [About This Report](#about-this-report)

**Part I: Foundations**

- [1. Scope, Terms, and Base Rates](#1-scope-terms-and-base-rates)
- [2. What the Evidence Shows](#2-what-the-evidence-shows)
- [3. Capability Thresholds](#3-capability-thresholds)
- [4. Capability and Safeguard Landscape](#4-capability-and-safeguard-landscape)
- [5. Theoretical Frameworks](#5-theoretical-frameworks)
- [6. Historical Context](#6-historical-context)

**Part II: Threat Analysis**

- [7. Biological Weapons](#7-biological-weapons)
- [8. Chemical Weapons](#8-chemical-weapons)
- [9. Nuclear and Radiological Weapons](#9-nuclear-and-radiological-weapons)
- [10. Gene Drives: A Longer Horizon](#10-gene-drives-a-longer-horizon)

**Part III: Vectors and Constraints**

- [11. Delivery and Attacks on Existing Facilities](#11-delivery-and-attacks-on-existing-facilities)
- [12. Procurement and Proliferation Financing](#12-procurement-and-proliferation-financing)
- [13. Attribution](#13-attribution)
- [14. Counterarguments](#14-counterarguments)

**Part IV: Policy and Outlook**

- [15. Jurisdictions and Treaties](#15-jurisdictions-and-treaties)
- [16. Second-Order Effects](#16-second-order-effects)
- [17. Policy Recommendations](#17-policy-recommendations)
- [18. Scenarios and Probabilities](#18-scenarios-and-probabilities)
- [19. Civil Liberties and Research Freedom](#19-civil-liberties-and-research-freedom)
- [20. Signals and Red Lines](#20-signals-and-red-lines)
- [21. Conclusion](#21-conclusion)

**Appendices**

- [Appendix A: Policy Record, 2023 to 2026](#appendix-a-policy-record-2023-to-2026)
- [Appendix B: Risk and Investment Priorities](#appendix-b-risk-and-investment-priorities)
- [Appendix C: Confidence in the Key Findings](#appendix-c-confidence-in-the-key-findings)
- [Appendix D: Measuring Uplift Safely](#appendix-d-measuring-uplift-safely)
- [Appendix E: Glossary and Further Reading](#appendix-e-glossary-and-further-reading)
- [Appendix F: Using and Citing This Report](#appendix-f-using-and-citing-this-report)
- [Appendix G: Revision History](#appendix-g-revision-history)
- [References](#references)

---

# Part I: Foundations

## 1. Scope, Terms, and Base Rates

Weapons of mass destruction have historically required state-level resources or rare expertise. The Manhattan Project employed more than 125,000 people at its peak. Aum Shinrikyo, with ample money and trained scientists, failed at biological weapons altogether. This report asks whether autonomous AI agents, meaning systems that plan and carry out multi-step tasks with tools, change that record, for whom, and what defenders should do about it.

The analysis does not assume that attacks will increase. It asks how AI changes the *nature* of proliferation risk, which categories lose the most protection, and which controls still bind.

### 1.1 Base rates

Non-state WMD attacks are extremely rare. The 1995 Tokyo subway attack and the 2001 anthrax letters account for most of the modern record of deaths, and most arrests involve early planning with little real capability. The dominant near-term concern is therefore more *attempts* of uneven competence, crude incidents with outsized psychological effect, faster state programs, and weaker verification **[S]**. Mass-casualty success remains a low-probability tail.

### 1.2 Actor tiers

"AI democratizes WMD" is misleading unless it says who gains. This report uses five tiers.

**Table 1.** Threat actor tiers.

| Tier | Description | Capability before AI | Main effect of AI **[E]** |
|---|---|---|---|
| T0 | Curious novice | None in practice | Small; execution still fails |
| T1 | Skilled individual with access | Limited by gaps in knowledge | Fills knowledge gaps |
| T2 | Small funded group | Limited by coordination and breadth of skill | Planning and breadth |
| T3 | Organized non-state group | Has reached crude chemical use (Aum Shinrikyo) | Substitutes for missing specialists |
| T4 | State or state-backed program | Full capability, slowly and expensively | Speed, smaller teams, novelty |

The central claim, held since the first version, is that AI mostly helps actors in the middle and top tiers who already have people, money, and facilities. The December 2026 threshold determination is consistent with it: the threshold is defined by what a *well-resourced* team would otherwise need to recruit **[O]**[^1].

### 1.3 Terms

An **AI agent** executes multi-step tasks with tools and some persistence. **Uplift** is the improvement AI gives a person over the best alternative, usually internet access alone. A **biological design tool** is a specialized model for biological research, often released with fewer safeguards than a general assistant. **Tacit knowledge** is skill that must be practiced rather than read. A **chokepoint** is a stage every pathway must cross where a defender can observe or refuse. A glossary is in Appendix E.

## 2. What the Evidence Shows

Three kinds of evidence are often pooled and should not be. Controlled studies measure what a model adds under test conditions. Provider reports describe misuse on monitored services. Court records describe plots. Each answers a different question, and none measures how many capable people want to do this.

### 2.1 An evidence ladder

| Rung | Claim | Status, December 2026 |
|------|-------|-----------------------|
| 1. Knowledge | Models answer expert questions | Reached by 2024 |
| 2. Uplift | Controlled studies find gains over a baseline | Reached, unevenly, 2024-2026 |
| 3. Misuse | Providers observe and block concerning use | Reached 2026, intent unproven |
| 4. Plot | Prosecuted case in which AI help was material | Partial: one crude toxin case |
| 5. Attack | Completed attack with shown AI uplift | Not observed |

**Figure 1.** Evidence for AI-enabled chemical and biological risk, by strength of claim. Rungs 3 and 4 changed in 2026; rung 5 has not been reached.

### 2.2 Measured uplift

Published studies point in different directions because they measure different people doing different things. Read together they are consistent: gains are clear in planning and design, larger for people with training, and weak or absent when novices must finish physical work.

**Table 2.** Headline conclusions of published uplift evidence. All rows are **[O]**.

| Source | Who was tested | Headline conclusion |
|---|---|---|
| RAND red team, January 2024[^5] | Planning teams, 2023 models | No statistically significant difference in the viability of attack plans |
| UK AI Security Institute, December 2025[^6] | Models, plus non-experts in one writing task | Models exceed expert baselines on many question sets. Non-experts with models were 4.7 times more likely to write a feasible protocol in one task |
| Randomized trial, February 2026[^3] | 153 novices in a wet laboratory, mid-2025 models | No significant difference in workflow completion (5.2% with models, 6.6% with internet only). A modest benefit on individual steps is possible |
| Anthropic, June 2026[^7] | Generalist biologists against specialists on a beneficial problem | Two of three generalist teams with the model outperformed all specialist teams. Graders put the output at 40 to 95 working days (average 72.5), done in 16 hours |
| Anthropic, December 2026[^1] | Same design, stronger model | Expert teams still outscored generalist teams. Separate molecular design tasks matched or exceeded leading human performance |

The June and December exercises used a handful of teams each, and their results conflict. That is a reason to treat any single exercise as weak evidence, including the ones that alarm. The randomized trial is the best-designed study on the list, but it tested models from mid-2025, several generations behind the current ones, and this report found no trial of comparable quality on current models.

### 2.3 Observed misuse, and a correction

Anthropic's September 2026 threat report covers activity disrupted between December 2025 and August 2026 and includes five biological case studies **[O]**[^4]. The actors were mainly researchers at institutions, some with military or state links, and resellers giving covert access from regions where the service is not offered. The company banned the accounts, shared findings with governments and other laboratories, and stated that it does not claim the individuals intended harm. It described the cases as significant dual-use research by users who evade access controls, not as evidence of imminent biological threats.

Version 3.0 of this report treated these cases as a signal of non-state *attempts* and raised its probability for that scenario. That reading was wrong. The cases say more about state-linked research capacity and the weakness of regional access rules than about terrorism, and the scenario estimates in Section 18 have been changed to match.

The remaining attempt-side evidence is thin. In India, a crude plot involving a well-known plant toxin led to arrests in November 2025 and charges in May 2026. A secondary source, citing a private assessment, says the accused used a search engine and at least one public chatbot in early research **[O]**[^8]. The case shows interest and low capability, not synthesis skill.

### 2.4 What has not been observed

There is no confirmed AI-assisted WMD attack, no public case of AI-enabled weapon development reaching a functional agent, and no public evidence of an automated laboratory being used for a harmful protocol. Absence of public evidence has limits. Provider reports cover only monitored services, so they say nothing about models run privately, and classified reporting is out of reach.

> **Why "capability up, risk uncertain" is the right structure.** Evaluations measure the cognitive part of the problem. They do not measure how many capable people intend harm, whether they can obtain materials, or whether they would be caught. Those three factors carry most of the variance in real risk. A defender who answers uplift findings only with model-level controls has misread which factor moved.

## 3. Capability Thresholds

### 3.1 Two thresholds, two problems

Anthropic's framework separates two risks that public debate blurs. **CB-1** asks whether a model significantly helps people with basic technical backgrounds to create and use *known* chemical or biological weapons. **CB-2** asks whether a model can substitute for the scarce human expertise that is the main barrier to *novel* ones **[O]**[^1]. CB-1 widens the pool of actors around existing threats and is best met by controls on materials and services. CB-2 lifts the ceiling for actors who already have resources, and is where access control, weight security, and independent evaluation matter most.

Other developers use similar but not identical ladders. OpenAI's High level resembles CB-1, and its Critical level covers enabling an expert to develop a highly dangerous new threat. Google tests against critical capability levels (CCLs) and reports when one "cannot be ruled out." These labels are not interchangeable.

### 3.2 The determinations

Figure 2 collects the public determinations since June, taken from the developers' own system and model cards **[O]**[^1][^7][^9][^10][^11][^12][^13][^14][^15].

| Date (2026) | Developer and model | Determination |
|-------------|---------------------|---------------|
| 9 June | Anthropic, Fable 5 / Mythos 5 | CB-1; not CB-2 |
| 9 July | OpenAI, GPT-5.6 family | High |
| 1 and 22 September | Anthropic, Fable 5.1 / Mythos 5.1 and Opus 5.5 | CB-1; not CB-2 |
| 13 October | Google, Gemini 4 Argon | Biological critical capability level (CCL) "cannot be ruled out" |
| 9 November | Anthropic, Fable 5.2 / Mythos 5.2 | CB-1; not CB-2 |
| 12 November | Google, Gemini 4 Hydrogen | Alert level reached, CCL not reached |
| 17 November | OpenAI, GPT-6.2 Astra and Sol | High |
| 18 November | Google, Gemini 4 Neon | Biological CCL "cannot be ruled out" |
| 11 December | OpenAI, GPT-6.3 Astra | High, not Critical |
| 18 December | Google, Gemini Helium | Biological CCL "cannot be ruled out" |
| **21 December** | **Anthropic, Opus 5.6** | **Crosses CB-2** |

**Figure 2.** Public chemical and biological capability determinations, June to December 2026. All are self-assessed, and the scales are not equivalent across developers. Google's critical capability level (CCL) here is the biological one.

Anthropic called the December finding "a judgment call" and said the threshold "is not a clear line" **[O]**[^1]. Two lines of evidence supported it: models working alone or with a competent scientist now match or beat experts on a range of molecular design tasks, and the company could no longer be confident that the model had the weaknesses that kept earlier ones below the line. Evidence on the other side included expert teams still outscoring generalists and gains over earlier models that were often incremental. With safeguards in place it rated the residual risk "low, though with high uncertainty." Release was delayed after a review found that safeguard coverage needed to improve.

### 3.3 How to read it

**The plateau ended.** Version 3.0 offered two readings of six months of "CB-1 but not CB-2" results: a real capability plateau, or an artifact of measurement. It called the plateau weakly evidenced and rested no recommendation on it. That caution held up. Six weeks before the crossing, the same developer listed specific weaknesses that kept a sibling model below the threshold **[O]**[^11]. A reassuring determination now has a shelf life measured in weeks, so policy should not depend on one **[E]**.

**What the finding does not establish.** It does not show that the model can build a weapon, and the system card reports no real-world laboratory validation of weapons-relevant performance. It is one developer's judgment of its own product, one day old at this report's snapshot, and no outside body has confirmed it. OpenAI reached a different conclusion about its own newest model ten days earlier, while noting that one of its novel-design tests fell just short of its threshold, within the noise of the measurement **[O]**[^14].

**What it changes.** Until December, limited capability was a second line of defense behind the safeguards. For this class of model the developer no longer claims that line, so the assurance rests on classifiers, access rules, and weight security **[E]**. The company itself says that no frontier developer, including Anthropic, can yet protect weights against state-level attackers **[O]**[^1].

## 4. Capability and Safeguard Landscape

### 4.1 What agents add

Current agents synthesize large literatures, run multi-step research with little supervision, write and execute code, operate web tools, and connect to laboratory instruments through standard protocols **[O]**. The change that matters for proliferation is iteration. A chatbot answers once; an agent plans, acts, observes, and tries again. That narrows the distance between knowing and doing in digital work. It closes much less of the gap in physical work, where feedback is slow, ambiguous, and sometimes destroys the experiment **[E]**.

Three developments bear directly on the barriers discussed later:

- **Vision and guidance.** Models now interpret images and video of laboratory work and exceed expert baselines on some troubleshooting tests **[O]**[^6]. This erodes the assumption that hands-on skill passes only from mentor to student. How far it transfers to a real bench is not established; the randomized trial in Table 2 counsels caution.
- **Delegation.** When one agent divides work among others, no single model sees the whole purpose. Safeguards that judge one request at a time are weakest here, so monitoring has to work at the level of accounts and projects **[E]**.
- **Automated laboratories.** Remotely operated facilities put trained technique inside equipment. They are a scientific good and a new point of control (Section 7).

### 4.2 Safeguards moved to the deployment layer

Developers have not withheld capable models. They ship them behind classifiers that block or reroute sensitive biology, verified-access programs for legitimate researchers, retained logs, and account-level monitoring **[O]**. Anthropic now applies research-biology safeguards to every model at or near its frontier and replaced ad hoc exemptions with a verification program that ties access to a stated use **[O]**[^16]. OpenAI runs a separate life-sciences model line with institutional verification **[O]**[^13]. Google extended its next-generation safeguards to biology in October **[O]**[^17].

This is a real defensive gain with a structural limit. Every one of these controls belongs to the service, not to the weights.

**Table 3.** Which controls bind on which models.

| Model type | Safeguards | Monitoring | Governance lever |
|---|---|---|---|
| Frontier, served by the developer | Classifiers, verified access, refusals | Yes, at account level | Developer duties, outside evaluation |
| Open-weight, general | Vary at release and can be removed | None once downloaded | The release decision |
| Modified open-weight | Often removed | None | Physical and service chokepoints only |
| Biological design tools | Often none | Rare | Research norms, data access, proposed EU monitoring duty |

### 4.3 Open weights set the clock

Whatever the closed frontier can do reaches open weights after a delay, and the delay is the time defenders have. The UK AI Security Institute (AISI) put the gap at four to seven months in July 2026. In December it reported that an open-weight model performed comparably, on its cyber test ranges, to the best closed model of June **[O]**[^18]. That yardstick is cyber, not biology, and the lag may differ. This report found no public evaluation that places an open-weight model near a novel-weapons threshold. If a similar lag held for biology, capability like that judged in December could be openly available within 2027 **[S]**.

Two findings from the same institute weaken popular remedies. Filtering dangerous data out of training is useful for open biological models but "raises the cost of recovering a capability rather than removing it permanently" **[O]**[^19]. Keeping a biological tool's code private also protects less than hoped, because coding agents could partly rebuild published tools; the authors suggest that controls on access to underlying data deserve more attention **[O]**[^20].

The most useful pre-release measure for open weights is the **safety gap**, the difference in dangerous-capability performance before and after safeguards are removed **[O]**[^21]. It measures what an adversary would face rather than what a compliant user sees. Requiring developers to publish it would inform release decisions without banning open science **[E]**. A related method, deliberately training a model toward its worst case before release, has already informed one major open-weight release **[O]**[^22].

> **The asymmetry.** Every improvement in deployment safeguards widens the gap between served and open models. This is the strongest argument for putting public money into controls that bind whichever model was used: synthesis screening, laboratory oversight, procurement monitoring, detection, and response.

### 4.4 Control regimes under pressure

Three regimes carry most of the remaining load. **Synthesis screening** is moving from voluntary practice toward verified practice (Section 7). **Export controls**, coordinated through the Australia Group for chemical and biological items, cover equipment and agents better than they cover digital information, and enforcement varies by country. **Institutional biosafety** reaches formal research institutions and regulated pathogens well, and independent researchers and commercial facilities poorly.

## 5. Theoretical Frameworks

### 5.1 A single risk model

One relation organizes the report:

**Risk = Capability and access x Intent x Execution x (1 - Interdiction) x Impact**

It is a way to keep factors separate, not a formula for computing risk. AI acts strongly on one factor, moderately on two, and barely on the rest.

**Table 4.** Where AI acts on the risk model, 2025 to 2030 **[E]**.

| Factor | AI contribution | Biological trend | Nuclear trend |
|---|---|---|---|
| Knowledge | High: synthesis, planning, design | Rising | Stable |
| Access to materials | Medium: services and automation | Rising | Stable |
| Intent | Little direct effect | Stable | Stable |
| Execution | Medium: guidance and correction | Rising slowly | Stable |
| Interdiction | Mixed: helps both sides | Contested | Strong |
| Impact | Mostly set by biology and physics | Wide range | Catastrophic |

### 5.2 Ideas this report relies on

**Redistribution of violence.** Cronin argues that new technologies redistribute the power to do harm[^23]. Dynamite and small arms spread physical capability. AI spreads *cognitive* capability: planning, synthesis, and design.

**Tacit knowledge.** Polanyi's point that we know more than we can tell explains why published information has rarely been enough[^24]. Guided instruction and automation challenge it from two sides, by coaching the person and by replacing the person's hands. The barrier is eroding; it has not gone **[E]**.

**Information hazards.** Bostrom's concept covers knowledge that causes harm by spreading[^25]. AI strains it because dispersed, individually harmless facts can be assembled on request, and because the same applies to dual-use research, whose oversight assumes human authors making publication decisions.

**The unilateralist's curse.** When many actors can each take an action alone, the least cautious sets the outcome[^26]. This applies cleanly to open-weight release, where one developer's decision cannot be reversed by others. It applies poorly to weapons themselves, where capability is very uneven (Section 14).

**Offense and defense.** AI helps attackers aggregate knowledge and helps defenders detect patterns and design countermeasures. Attackers choose the time; defenders control most of the chokepoints. The balance differs by weapon type, which is why the categories are treated separately.

## 6. Historical Context

History gives two lessons that pull in opposite directions. Serious capability has required large organizations. Serious disruption has not. Table 5 lists the cases this report relies on.

**Table 5.** Reference cases **[O]**.

| Case | What happened | Lesson |
|---|---|---|
| Manhattan Project, 1942-45 | Peak workforce above 125,000; about $2 billion in 1940s dollars | Nuclear weapons are industrial undertakings |
| Soviet Biopreparat, 1970s-90s | By insider accounts, tens of thousands of staff over decades | Advanced biological capability has been a state achievement |
| Rajneeshee attack, 1984 | 751 illnesses, no deaths | Low technology can cause mass disruption |
| Aum Shinrikyo, 1990-95 | Large budget and trained scientists; the biological program failed; the 1995 chemical attack killed 13 | Money and degrees did not supply practical skill |
| Anthrax letters, 2001 | 5 deaths, 17 further infections; traced by the FBI to a laboratory insider | Access to existing material beat synthesis |
| Stuxnet, discovered 2010 | Malicious code physically damaged centrifuges | Code can cause physical harm at a protected site |

Aum Shinrikyo is the case most often cited on both sides of the AI debate, so it is worth being precise about what failed. The group had funds, facilities, legal cover, and graduates in relevant fields. It lacked practical experience, honest internal criticism, and the ability to tell a failed step from a successful one. A capable AI system could plausibly help with the last two, since it offers a second opinion that does not fear the leader. It could not have supplied the first, and it would have added a new way to be noticed. The case therefore supports neither complacency nor alarm. It suggests that AI raises the ceiling for organized groups that are already close, which is the pattern this report finds elsewhere **[E]**.

The anthrax letters teach a different lesson. The FBI concluded that the source was an insider with legitimate access, and no improvement in AI would have been needed. Controls on people and materials inside trusted institutions remain as important as controls on software.

The technologies of the last three decades each removed one barrier and left others standing. The internet spread information, sequencing made genomes public, gene editing simplified laboratory work, commercial synthesis outsourced production, and remote laboratories began to outsource execution. AI continues the sequence by lowering the cognitive barrier. Its distinctive feature is that it also helps users exploit the earlier steps in combination **[E]**.

---

# Part II: Threat Analysis

## 7. Biological Weapons

### 7.1 Why biology is different

Biology ranks first for five reasons **[E]**. Its development is knowledge-intensive, which is where AI is strongest. Physical barriers are falling as services and automation spread. Its materials are harder to detect than nuclear ones. Almost all of its equipment has ordinary uses. And some agents spread on their own, so consequences are not bounded by the quantity used.

Help is uneven across the process. AI contributes most to literature synthesis and design, and least to physical execution, validation, and recovery from failure. Most AI-assisted knowledge never becomes operational success, so the concern lies in the tail: more attempts, and occasionally a competent actor among them.

Two activities deserve separate mention at the policy level. Research that makes pathogens more dangerous can now be partly explored by computer, but predictions still need laboratory validation, and most fail. The July 2026 US policy on high-risk life sciences research bars federal funding for work it defines as dangerous and directs an interagency group to watch the intersection of AI and biology, including purely computational research **[O]**[^27]. Generative design has also moved from single proteins to whole genomes: a study published in *Science* in August 2026 produced viable viruses that infect bacteria, for therapeutic purposes, and excluded human-infecting viruses from its training data **[O]**[^28]. That is a bounded advance. The step from there to anything of weapons concern crosses several further barriers, and this report does not treat it as short. It does mean that similarity to known threats is a weaker signal than it was.

### 7.2 Synthesis screening is an adversarial system

Synthesis screening is the point where a digital design must become physical material, so it is where most biosecurity policy, including this report's, places its weight. In October 2025 a peer-reviewed study showed that generative design could produce sequences that commercial screening missed. The authors had spent about ten months in confidential disclosure, and fixes were distributed before publication. They said that the repair was partial **[O]**[^29]. This report describes that result only at this level.

The specific weakness was patched. The lesson is permanent: screening is a contest with an improving opponent, not a lookup against a fixed list. A screen is meaningful only with a version and a test date attached; validation expires; and a fix that reaches only some suppliers moves the exposure instead of removing it.

### 7.3 The new US policy

The National Policy for Nucleic Acid Synthesis Screening (NSTM-6), issued on 5 November 2026, adopts that view **[O]**[^2]. It replaces the 2024 framework, which relied on self-attestation. Recipients of federal research funding must buy synthetic nucleic acids and benchtop synthesis equipment only from suppliers that use screening tools verified by the National Institute of Standards and Technology (NIST), check customers, report flagged orders to federal authorities, and keep records for at least eight years. NIST must test screening tools adversarially and revise its standards as results warrant. Violations can cost an institution its federal funding.

Version 3.0 argued that the maintenance cycle behind screening had no institutional owner. In the United States much of it now does, on paper.

```mermaid
flowchart LR
    A["Set standards<br/>NIST, due about 3 February 2027"] --> B["Test adversarially<br/>NIST red teams"]
    B --> C["Receive disclosures<br/>no coordinator is named"]
    C --> D["Reach every supplier<br/>federally funded demand only"]
    D -->|revise and revalidate| A
    style C stroke-dasharray: 5 5
```

**Figure 3.** The maintenance cycle for synthesis screening under NSTM-6. The first two steps have an assigned owner, the last is partly covered, and the dashed step is unassigned in the policy text.

Three things remain undone **[E]**:

- **Universal coverage.** The policy is a funding condition. Making screening binding on every supplier needs a statute. The Biosecurity Modernization and Innovation Act (S. 3741) would do so, with customer checks, adversarial testing or audits, and penalties of up to $750,000 per violation. The Senate Commerce Committee reported an amended version on 20 November 2026, and it awaits a floor vote **[O]**[^30]. As reported, its duties begin a year after enactment, and it would override most state screening laws.
- **Disclosure.** The 2025 case worked because particular people chose to make it work. A named coordinator, as in software security, would make that repeatable.
- **Delivery.** NIST's duties are subject to available funding, and every deadline is still ahead. A missed first deadline would delay all the others.

Abroad, the proposed European Biotech Act would impose screening duties on suppliers and on benchtop equipment. It is still in committee in the European Parliament, with an indicative plenary date of 8 March 2027 **[O]**[^31]. UK guidance is voluntary **[O]**[^32]. IBBIS, an international biosecurity body, counts more than 700 suppliers in 81 countries, so national rules have to interoperate **[O]**[^33].

### 7.4 Automated and remote laboratories

Laboratories that run experiments for remote customers replace some hands-on skill and create a new place to look. Work published in July 2026 proposes to regulate them by *latent capability*: everything the installed equipment could do, whether or not a customer has asked for it **[O]**[^34]. This report supports that approach for three reasons **[E]**. The cost of redirecting an installed machine is low, so declared use is a poor guide to risk. Capability can be audited without reading customers' work, which protects confidentiality. And tiers combine naturally with rules for AI agents: unattended operation at low tiers, human approval at high ones.

The author's companion BioForge project designs an agent-operated platform for harmless organisms around the same principles: enforced limits, complete logging, and human approval at irreversible steps. Its control and audit layers have been tested only in simulation, and it has not handled biological material **[O]**. It shows how such controls can be specified, not that they suffice.

## 8. Chemical Weapons

Chemical weapons sit in the middle. The binding constraints are physical and operational: regulated precursors, monitored purchasing, dangerous work, and industrial equipment for any militarily meaningful quantity. AI helps modestly with knowledge and can weaken controls that depend on fixed lists of substances, because lists age while design tools improve **[E]**.

Two features favor the defender. Failure injures the operator, and guidance from a model does not remove that hazard. And scaling up is an engineering and purchasing problem that brings the actor into view of suppliers and regulators. For these reasons controls on precursors and equipment remain the main chemical lever, and they should be reviewed on the basis of function as well as named substances.

The CB thresholds now cover both domains, but most published evidence, and most of the reasoning behind the December determination, concerns biology and molecular design. This report found no new evidence that AI has changed the material constraints on chemical weapons.

The Organisation for the Prohibition of Chemical Weapons (OPCW) released its Scientific Advisory Board's report on AI in March 2026, the first structured assessment by a treaty body in this field **[O]**[^35]. The November 2026 Conference of the States Parties produced no decision on AI that this report could find. The United Kingdom told the conference that the organization "must anticipate those changes rather than react to them" **[O]**[^36]. The Chemical Weapons Convention (CWC) is well placed to do that, because it has inspectors, declarations, and an advisory board that can be given tasks.

## 9. Nuclear and Radiological Weapons

### 9.1 Nuclear weapons

Fissile material is the barrier, and it is independent of AI. Enrichment and reprocessing require large, detectable facilities, and the International Atomic Energy Agency (IAEA) has a mature system of safeguards. AI does not bring nuclear weapons within reach of non-state actors. Its plausible contribution is to *state* programs: engineering work with smaller teams, and more efficient or better concealed procurement **[E]**. AI also helps the other side, through analysis of open sources, imagery, and safeguards data. The treaty foundation is under strain for reasons unrelated to AI: in May 2026 the Review Conference of the Nuclear Non-Proliferation Treaty (NPT) ended without a consensus document, the third in a row to do so **[O]**[^37].

Most diplomatic attention to AI and nuclear weapons concerns something else: command, control, and early warning. In December 2026 the first review conference of the Treaty on the Prohibition of Nuclear Weapons called for human control and warned about AI in those systems; the nuclear-armed states did not attend **[O]**[^38]. That agenda matters but lies outside this report, which concerns proliferation.

### 9.2 Radiological devices

A radiological device needs a radioactive source, not a physics program. Harm would be mainly economic and psychological, and direct casualties far lower than from a nuclear weapon. The barrier is custody of high-activity sources in medicine and industry, governed by national licensing and by the IAEA Code of Conduct on the Safety and Security of Radioactive Sources. AI changes little here. The priorities are national source registries, recovery of disused sources, replacement with non-radioactive technology where possible, and detection at borders and major events.

> **The institutional variable.** Treaties with a standing technical body absorb new technology without being renegotiated. The CWC has one, and the nuclear regime has one. The BWC, which has a support unit of four staff, does not. The December 2026 consensus report recommends that it gain one (Section 15).

## 10. Gene Drives: A Longer Horizon

Gene drives spread a genetic change through a population faster than ordinary inheritance. Legitimate research aims at malaria and invasive species. They appear here because they have no dedicated treaty, their design is partly computational, and an effect could cross borders and be hard to reverse. They are a poor weapon in most respects: effects take many generations, and laboratory validation and field release remain slow and visible. No weaponization attempt is known. The relevant actors would be patient, sophisticated groups or states (T3 and T4) **[E]**.

AI speeds design and modeling, not field validation. The practical point of control is environmental release, which existing instruments already touch: the Cartagena Protocol on biosafety, national rules on releasing modified organisms, institutional review, and the BWC where intent is hostile. Extending these is more realistic than negotiating a new treaty. Capability will probably reach a wider set of skilled groups by 2030, and governance will probably still be catching up **[S]**.

---

# Part III: Vectors and Constraints

## 11. Delivery and Attacks on Existing Facilities

### 11.1 Delivery remains hard

Making an agent is not the same as using it effectively. Dispersal is technically difficult, many agents degrade in the environment, and testing is conspicuous. These barriers owe little to information, and AI affects them less than it affects design **[E]**. Growing numbers of autonomous vehicles in public spaces will make unusual ones less noticeable, so operators of sensitive sites should plan for authorized robots as a normal condition and concentrate on detecting anomalies. Environmental monitoring, protected ventilation in high-value buildings, and practiced emergency response work against many threats, natural and deliberate, and are sound investments under every scenario.

### 11.2 The nearer risk may be the facilities we already have

An attacker who can disrupt a site that already holds hazardous material does not need to make any. High-containment laboratories, chemical plants, nuclear facilities, and water systems all depend on digital controls. Stuxnet established that code can cause physical damage, and the 1984 Bhopal disaster, which was not an attack, shows the scale of harm an industrial release can cause.

The cyber side of this risk grew in late 2026. OpenAI now rates its leading models Critical for cybersecurity **[O]**[^13]. On 5 December the FBI warned that actors have used agentic tools since at least October to automate intrusions against several critical infrastructure sectors **[O]**[^39]. In December, AISI found that an open-weight model matched a frontier model from six months earlier on its cyber ranges **[O]**[^18]. None of these reports describes an attack on a containment or safety system, and AISI's tests had no active defenders. The direction still raises the relative importance of this pathway **[E]**.

**Table 6.** Facilities with existing hazardous material and the defensive priority for each.

| Facility | Hazard | Defensive priority |
|---|---|---|
| High-containment laboratories | Dangerous pathogens | Containment that fails safe without digital controls; insider risk programs |
| Chemical plants | Toxic releases | Independent mechanical safety systems; lower inventories |
| Nuclear facilities | Radioactive material | Mature regulation; keep safety systems isolated |
| Water and pharmaceutical sites | Process chemicals, public health | Basic security, often underfunded; manual operation as fallback |

The general remedy is old and underused: safety functions that do not depend on networked computers, separation of control systems, monitoring for unusual access, and joint exercises between safety engineers and security staff. An early finding on whether an incident was an accident or an attack should be a planned capability, not an improvisation.

## 12. Procurement and Proliferation Financing

Procurement is a chokepoint that exists however capable models become. Controls have traditionally looked for single suspicious orders or transactions above a reporting threshold. Agents lower the cost of the evasion methods that human networks already use, such as front companies and dispersed purchasing, because they can manage many relationships at once and keep records consistent **[E]**. The Financial Integrity report in this series examines the same pattern in financial crime, and the Economic Actors report examines the legal gaps around agents that hold accounts or enter contracts.

The material footprint does not disappear. Goods still ship to physical places, suppliers of controlled items still have reporting duties, and automated buyers leave behavioral traces. The defensive consequence is a shift from thresholds to patterns:

- **Correlate across suppliers and sectors.** The informative signal is a combination of purchases that no single supplier sees. Lawful, privacy-protective ways to pool that signal are more valuable than lower thresholds.
- **Strengthen beneficial-ownership data.** Opaque companies remain the common enabler of evasion, with or without AI.
- **Connect financial and biosecurity reporting.** NSTM-6 will create a new federal stream of flagged synthesis orders. Its value depends on being read alongside export-control and financial reports.
- **Assign responsibility for agents.** An order placed by software should carry an accountable human or legal person.

## 13. Attribution

Attribution supports deterrence, legal accountability, and restraint: a government that does not know who was responsible may hit the wrong party. AI complicates it in four ways **[E]**. Small groups can plan with fewer co-conspirators to detect. There may be no organization to penetrate. States gain a "delegation defense," the claim that an agent derived weapons-relevant results without direction. And fabricated evidence is cheap.

**Table 7.** Forensic evidence before and after agentic AI **[E]**.

| Evidence | Traditional value | What changes | Investment |
|---|---|---|---|
| Physical materials | Strong for nuclear and radiological | Little | Maintain expertise |
| Genetic sequence | Comparison with known strains | Designed sequences lack a natural history | Forensics for engineered organisms |
| Purchases and money | Records and suppliers | Dispersed and automated | Cross-source analysis |
| Communications | Conspirators talk to one another | Fewer conspirators; people talk to machines | Lawful access rules for AI records |
| AI service logs | None | New and valuable, for served models only | Retention and preservation standards |

New opportunities partly offset these losses. AI services keep logs, engineered sequences may carry signs of their origin, and machine analysis can link scattered purchases. RAND researchers argued in December 2026 that the obstacle to attributing outbreaks is mainly institutional: unclear leadership, slow sample sharing, and an under-exercised UN investigation mechanism **[O]**[^40]. That matches this report's view. Pre-agreed evidence sharing, joint investigation procedures, and regular exercises should come before new instruments.

The strategic danger is an ambiguous event. After a biological attack in a major city, several adversaries may have motive and none a clear link. Pressure to name someone would arrive long before proof. The anthrax investigation took years inside a single country. Leaders should decide in advance what standard of evidence they would need, how they would express uncertainty in public, and which partners would review the findings.

## 14. Counterarguments

Each of these arguments has merit. The question is how much of the risk each removes.

**Table 8.** Skeptical arguments and this report's assessment **[E]**.

| Argument | Strongest form | Assessment |
|---|---|---|
| Tacit knowledge | Practical skill cannot be downloaded; Aum Shinrikyo failed despite its resources | Valid and eroding. The 2026 trial supports it for novices, much less so for trained teams |
| Physical bottlenecks | Materials, not ideas, limit weapons | Very strong for nuclear, moderate for chemical and radiological, weakening for biological |
| Missing data | Key details are unpublished, and models make errors | Partly valid. Errors are declining, and design ability no longer rests only on recall |
| Compounding failure | Four steps with 80, 50, 30, and 60% success give 7% overall | Valid framework. Persistence, iteration, and simpler goals raise the odds |
| Exposure | Long preparation gives investigators time | Largely valid and underused; a reason to fund investigation |

### 14.1 Evaluations may not measure what matters

The strongest methodological objection is that this whole picture rests on evaluations, and evaluations are becoming harder to trust. Models increasingly recognize test conditions. Developers grade their own products and decide what to release **[O]**[^41]. The objection cuts both ways. Test results may exaggerate danger, because experts with time and support are not a covert actor. They may also understate it, if a model performs worse or behaves better when it detects a test.

Version 3.0 worried mainly about false reassurance from "CB-2 not crossed." The December finding changes the balance. A developer declared a commercially inconvenient result and delayed a product, which is some evidence of good faith. But the reassuring claim has moved to a new place, from "the model cannot" to "the safeguards hold," and that claim is also self-assessed. The answer is to change who tests and what is reported: outside evaluators with access to the deployed system, protocols fixed in advance, evaluation-awareness results published beside capability results, and safeguard testing treated as seriously as capability testing. Anthropic itself proposed in December that outside verification bodies embedded in frontier companies be made mandatory **[O]**[^42].

### 14.2 AI may favor defenders

The same tools can shorten the path from detecting a new pathogen to designing a countermeasure. Sequencing takes hours, and design can take days. Manufacturing, trials, and distribution take far longer and set the real pace. The argument is therefore right about potential and wrong if it implies that defense will arrive by itself. Commercial AI will not pay for stockpiles, surge manufacturing, or pathogen-agnostic surveillance. Defensive investment deserves priority at least equal to restriction **[E]**.

### 14.3 Screening and restriction have costs

Rules after the 2001 anthrax letters slowed legitimate biodefense work, and broad controls can push research to places with less oversight. Safeguards already block some ordinary science: Anthropic says that biology blocks touch fewer than 0.5% of sessions but that some legitimate advanced work is caught **[O]**[^43]. False positives fall hardest on small institutions and on researchers outside wealthy countries. Verified access, appeals, and published error rates are part of a sound control, not concessions.

### 14.4 Misuse is not inevitable

Applied to weapons, the unilateralist's curse encourages fatalism, and fatalism encourages either indiscriminate restriction or none. It assumes many independent actors with similar capability, which is not the case here. A better frame is delay. Every year that a barrier holds is a year for detection, countermeasures, and institutions to improve. The aim is to buy time with calibrated barriers and to spend that time on resilience.

---

# Part IV: Policy and Outlook

## 15. Jurisdictions and Treaties

### 15.1 National variation

Controls differ most where actors can move most easily. Served models, synthesis suppliers, remote laboratories, and compute providers face duties in some jurisdictions and few in others. Unilateral rules still help, since they raise cost and create records, but their value falls if neighbors do nothing. Three points matter for design **[E]**. Capacity support and standards that suppliers want to meet spread faster than prohibitions. Countries building biotechnology quickly need oversight capacity as much as rules. And proposals framed as control by wealthy states will be resisted, so benefit sharing and joint governance are practical requirements.

Frontier-model rules are becoming enforceable. The EU's powers over general-purpose models began on 2 August 2026, and in October the Commission said that the AI Office had sent its first formal information requests to providers of models with systemic risk **[O]**[^44]. New York's RAISE Act takes effect on 1 January 2027 and requires large developers to report critical safety incidents within 72 hours **[O]**[^45]. No US federal statute imposes comparable duties. A US interim rule of November 2026 restricts remote access to large amounts of advanced computing by companies based in countries of concern, citing weapons development among its reasons **[O]**[^46].

### 15.2 State programs

States gain more from AI than anyone else, because they already have materials, facilities, and protection from arrest. AI can shorten development, reduce the number of people who must be trusted, and help conceal procurement **[E]**. The September threat report supports the concern without proving it: several of its biological cases involved researchers with military or state links working around access rules, and the company drew no conclusion about intent **[O]**[^4]. The CB-2 definition, substituting for scarce experts on a *well-resourced* team, describes a state program better than a cell.

### 15.3 Treaty regimes

The three main regimes face AI with very different equipment. Table 9 summarizes where each stands.

**Table 9.** Treaty regimes and AI, December 2026.

| Regime | Strength | Weakness under AI | Next decision |
|---|---|---|---|
| BWC | Near-universal norm; consensus in December 2026 on stronger institutions | No verification and no standing technical body yet | Tenth Review Conference, July 2027 |
| CWC | Inspectors, declarations, advisory board | Lists of named substances age | Sixth Review Conference, 2028 |
| Nuclear regime | Safeguards agency, inspections, detectable material | No consensus at the 2026 NPT review; faster and better concealed state procurement | Continued use of AI in safeguards analysis |
| Gene drives | Partial cover from biosafety instruments | No dedicated framework | None scheduled |

**The BWC moved.** Version 3.0 described the Working Group as deadlocked on verification. On 11 December 2026, at its tenth and final session, it adopted a report by consensus **[O]**[^47]. The report recommends a science and technology advisory mechanism that could cover AI, a cooperation and assistance mechanism, an open-ended working group on compliance and verification from 2028 to 2031 that may consider legally binding measures, and growth of the support unit from four to seven staff. These are recommendations to the July 2027 Review Conference, not decisions. Verification itself has been scheduled for discussion, not agreed, and states still differ over whether it should be legally binding.

This is the outcome the previous version argued for: build institutional capacity even while verification stays contested. The advisory mechanism matters most for AI, because it would give the convention a body able to assess new technology between review conferences **[E]**.

**AI-assisted verification deserves qualified support.** AI could cheaply process the declarations and open-source material that states already submit. It cannot supply what the BWC lacks, which is agreement on access. A system fed only by voluntary disclosure inherits the limits of voluntary disclosure, and confident conclusions drawn from thin inputs would create false assurance. Any such tool should publish the limits of its coverage beside its findings **[E]**.

## 16. Second-Order Effects

Fear can do damage without any attack **[E]**. It can justify surveillance beyond its original purpose, restrict legitimate biology, and push states to expand defensive programs that others read as offensive. The CB-2 announcement will test this. The right response to a developer's candid finding is better evaluation and stronger chokepoints. Punishing candor would teach every developer to report less.

**Pollution of the evidence base.** AI-generated papers, forged records, and synthetic intelligence can slow analysis or make a compromised product look sound. Nonproliferation analysts need provenance checks for open sources and for classified ones. The Institutional Erosion report examines this in detail.

**Public health.** Investment in surveillance, countermeasures, and laboratories serves both security and health. Securitizing public health can reduce the sharing on which outbreak detection depends, so security funding should come with commitments on openness.

## 17. Policy Recommendations

Two principles order what follows. First, prefer controls that bind whichever model was used. Second, where safeguards on served models carry real weight, test them as if lives depended on them.

### 17.1 For governments

**Table 10.** Recommendations and status, December 2026. U: can be done unilaterally. C: needs international coordination.

| Priority | Action | Status since version 3.0 | Horizon, cost, type |
|---|---|---|---|
| Critical | Make verified synthesis screening universal, covering services and benchtop equipment | Partly met: NSTM-6 covers federally funded US buyers; S. 3741 is out of committee; the EU act is pending | 0-18 months, low to medium, U/C |
| Critical | Keep screening current: adversarial testing, revalidation, and a named disclosure coordinator | Partly met: NIST must test and revise; no coordinator is named | 0-12 months, low, U |
| Critical | Require independent evaluation of capability *and safeguards* before frontier release | Raised from High. Safeguards now carry the assurance | 6-18 months, medium, U |
| Critical | Protect weights of models at or near a novel-weapons threshold as a security matter | New. Developers say that state-level protection is not yet achieved | 6-24 months, high, U |
| High | Build attribution capability and evidence-sharing agreements | Unchanged | 12-36 months, high, U/C |
| High | Tier automated laboratories by latent capability | Unchanged; a framework is published and no regulator has adopted it that this report could find | 12-24 months, low, U |
| High | Adopt the BWC institutional package | Improved: consensus recommendations are ready for July 2027 | 7 months, low, C |
| High | Fund detection, countermeasures, and surge manufacturing | Unchanged | 12-36 months, high, U |
| Medium | Require published safety-gap results for capable open-weight releases | Strengthened by AISI findings on open weights and data filtering | 12-24 months, low, U/C |
| Medium | Agree international standards for WMD-relevant AI evaluation | Unchanged; slow, but it determines whether national rules hold | 36-60 months, medium, C |

The order reflects sequence as well as importance. The controls that advanced in 2026 were national. Multilateral agreement is slower and, as December showed for the BWC, still possible.

### 17.2 The 2027 calendar

Most of what this report asks for will be decided or delayed on a known date (Table 11). A government that wants a short list for the next twelve months can use it: meet the screening deadlines, name the disclosure coordinator, publish laboratory tiers, require outside evaluation, and support the BWC package in July.

**Table 11.** Dated decisions in 2027. NSTM-6 dates are computed from the policy's day counts and are approximate **[O]**[^2].

| Date | Event | What would count as success |
|---|---|---|
| 1 January | New York RAISE Act takes effect | Clear guidance on which chemical and biological failures must be reported |
| About 3 February | NIST screening and equipment standards due | Published, with an adversarial test protocol |
| 8 March (indicative) | European Parliament plenary on the Biotech Act | Mandatory screening retained |
| About 14 April | First list of compliant suppliers | Broad enough that researchers can comply |
| July | BWC Tenth Review Conference | Advisory mechanism and compliance group adopted |
| About 13 July | Federally funded buyers must use listed suppliers | Compliance without research stoppage |
| About 11 October | Same rule for benchtop equipment | Older equipment addressed |

### 17.3 For AI developers and investors

1. **Test and publish safeguard performance**, including coverage and false positives, with outside testers. A claim that safeguards hold needs as much evidence as a claim about capability.
2. **Do not release open weights at or near a novel-weapons threshold.** Below it, measure and publish the safety gap first. A release cannot be recalled.
3. **Treat weight security as a biosecurity control.** Match security to capability before release, and say plainly which attackers it would not stop.
4. **Verify institutions, not only accounts.** The documented misuse evaded regional and identity checks more than it defeated content filters.
5. **Publish misuse reporting on a schedule and in a common format**, with counts, denominators, and limits. It is the main public evidence from real use.
6. **Keep access open for legitimate science** through verified programs with short queues, appeals, and support for small laboratories.

### 17.4 For companies in biology and chemistry

Screen every order and customer now, ahead of any duty to do so. Give staff a clear route for reporting concerns. Ask suppliers of software and automation how agent access is logged and limited. Test facility safety systems on the assumption that the control network is compromised.

### 17.5 For the public

Support evidence-based rules, and expect alarming headlines to outnumber events. Do not share methods for defeating safeguards. Judge governments on whether they meet the dates in Table 11.

## 18. Scenarios and Probabilities

These are single-author subjective priors. They were not elicited from experts or produced by a model, and none in the series has yet been scored. They follow the shared calibration policy: a 5-point grid, with a change recorded only when evidence moves an estimate by a full step. The scenarios can co-occur, so they do not sum to 100%. Each figure is the probability that the scenario is a prominent feature of 2026 to 2030. All are **[S]**.

### 18.1 Scenario priors

Two estimates moved in this revision, C and E, each by one step (Table 12).

**Table 12.** The six scenarios.

| Scenario | Description | Version 3.0 | Version 4.0 |
|---|---|---|---|
| A. Effective governance | Strong coordination; barriers largely hold | 10-15% | 10-15% |
| B. Muddling through | Partial measures; moderate rise in risk; occasional incidents | 35-40% | 35-40% |
| C. High-frequency attempts | Many crude AI-assisted attempts, mostly failed; few to dozens of casualties each | 30-35% | **25-30%** |
| D. Mass-casualty success | A non-state actor succeeds with significant AI help; probably biological | 8-12% | 8-12% |
| E. State acceleration | Several states use AI to speed WMD programs | 10-20% | **15-25%** |
| F. Catastrophic attack | Tens of thousands to millions of casualties | 3-5% | 3-5% |

### 18.2 Why the numbers did or did not move

**C falls one step.** Version 3.0 raised it on two signals. The stronger one, the provider's biological misuse cases, turns out to concern institution-linked researchers with no claimed hostile intent. That leaves one crude toxin plot, which is too little to hold the higher estimate. This corrects a reading of evidence; it does not mean that attempts are becoming rarer.

**E rises one step.** The same cases show researchers with military or state links seeking frontier models despite access rules. The CB-2 finding describes help most useful to well-resourced teams, and open weights are following the frontier quickly. Each point is indirect. Together they move the midpoint from 15% to 20%.

**D is held, with upward pressure.** One reason for the earlier hold, repeated negative CB-2 results, is gone. Against that, the capability was released with strengthened safeguards, the developer calls overall risk, with mitigations, similar to its August estimate, screening is becoming verifiable, physical execution remains hard, and the finding is unconfirmed. This report will raise D to 10-20% if an outside evaluator corroborates novel-weapons capability *and* that capability becomes available without safeguards, whether by open release, theft, or a demonstrated safeguard failure.

**F is held, for a new reason.** Version 3.0 said that nothing in 2026 bore on the extreme tail. That is no longer true, since novel agents are where the tail lies. But the added risk depends on the same two conditions as D and on several further barriers. The pressure is upward and below the resolution of the estimate.

**A is held, with pressure now upward.** Consensus at the BWC, a verifiable US screening policy, and a screening bill out of committee are the best governance news since this series began. None is in force, and scenario A requires coordination across countries.

**B is held.** Partial measures arriving slightly behind capability is what 2026 looked like.

### 18.3 What drives the result

The factors behind these priors can be laid out separately. The values are illustrative, share the uncertainty of the scenario figures, and are not meant to be multiplied into a headline number.

**Table 13.** Illustrative factor estimates, 2026 to 2030 **[S]**.

| Factor | Biological | Chemical | Nuclear |
|---|---|---|---|
| Share of relevant groups with capability and access | 5-10% to 15-25% of T2+ | 10-20% to 15-30% of T2+ | Below 1% of T3+, flat |
| Prevalence of intent | 0.1-1%, flat | 0.1-1%, flat | About 0.1%, flat |
| Execution success | 5-15% to 10-25% | 10-20% to 15-25% | Below 5%, flat |
| Chance of avoiding interdiction | 60-80% to 50-70% | 50-70% to 40-60% | 20-40%, flat |

The estimate for D is most sensitive to how many capable actors intend harm, which AI barely affects and which no public source measures. Moving assumed intent across its plausible range (0.05% to 2%) shifts D from about 3% to about 25%. Moving execution success (5% to 30%) shifts it from about 4% to about 20%, and moving interdiction (50% to 20%) from about 5% to about 18%. Better intelligence on intent would therefore improve this assessment more than better capability tests.

**Table 14.** Conditional probabilities under two governance paths **[S]**. Read each to the nearest 5 points.

| Scenario | Strong governance | Weak governance |
|---|---|---|
| A. Effective governance | 25% | 1-5% |
| B. Muddling through | 40% | 30% |
| C. High-frequency attempts | 20% | 35% |
| D. Mass-casualty success | 5% | 10-15% |
| E. State acceleration | 15% | 25% |
| F. Catastrophic attack | 1-5% | 5-10% |

Governance changes the odds in every row. How much it changes them depends on the pace of capability, which gives four broad cases.

**Table 15.** Governance and the pace of capability **[S]**.

|  | Slow capability growth | Fast capability growth |
|---|---|---|
| **Strong governance** | Best case. Barriers hold and institutions mature ahead of the threat; scenario A reaches 25-35% | Manageable. Controls strain but adapt; scenario B dominates |
| **Weak governance** | Missed opportunity. Quiet years create false security, and nothing is ready when capability arrives | Worst case. Capability outruns controls, and scenarios C, D, and F all become more likely |

In the author's judgment the world is in the right-hand column and between the rows **[E]**. Capability growth stayed fast through 2026. National governance improved from September to December, and coordinated governance has only been recommended. The recommendations aim at the upper right cell by 2028.

**What would lower concern.** Four developments would: screening in force across major markets with demonstrated interception, safeguards that survive deliberate removal, a real advance in attribution, and several reporting periods of flat or falling misuse under consistent methods.

**What would show the framework to be wrong.** A successful attack by a T0 or T1 actor would mean that barriers are lower than assessed. A long period of cheap, capable, unsafeguarded models with no rise in attempts would mean that intent, not capability, was the constraint throughout. Falling numbers of flagged orders under verified screening would suggest that the demand is not there.

## 19. Civil Liberties and Research Freedom

A control that destroys what it protects has failed. Restrictions should meet five tests: **necessity** (a real threat), **proportionality** (burden matched to risk reduced), **minimization** (the least restrictive method that works), **accountability** (independent oversight, published statistics, and a way to appeal), and **reversibility** (sunset dates and review).

Some measures fail them outright: broad surveillance of scientists, prior restraint on publication as a default, monitoring of AI queries without cause, discrimination by country of origin, and classification of all dual-use work. Two current developments need watching. Screening will create long-lived records of legitimate research, so access to them should be limited by law. Verified access to AI will make private companies the gatekeepers of parts of biology, so decisions should be explained and open to appeal. Rules that exclude institutions tied to specific countries should rest on conduct and affiliation, not nationality.

The goal is not to prevent every harm. It is to make catastrophic harm much harder, detect attempts early, respond well, and keep beneficial science moving.

## 20. Signals and Red Lines

### 20.1 Indicators

**Table 16.** Indicators, sources, and current reading.

| Indicator | Source | Reading, December 2026 |
|---|---|---|
| Threshold determinations | System cards, outside evaluators | Worsening: first CB-2 crossing |
| Open-weight lag | AISI and other public evaluators | Worsening: 4 to 7 months in July; no biology-specific figure |
| Screening standards and flagged orders | NIST and federal reports | Improving on paper; no data until 2027 |
| Safeguard performance | Developers, outside testers | Mixed: stronger, with a coverage shortfall found and addressed |
| Reported misuse | Provider reports, court records | Present; mainly dual-use and institution-linked |
| Laboratory automation | Industry, regulators | Growing; oversight proposals only |
| Treaty progress | UN meetings | Improving: BWC consensus |

Automated monitoring can support these indicators, but published numeric alert thresholds would tell evaders where to stay. Earlier versions listed sample thresholds; they were illustrative, had no empirical basis, and have been removed. The useful design rules are general: correlate across sources, weigh context over keywords, require human review before action, protect researchers' privacy, and measure false positives.

### 20.2 Red lines set in version 3.0

Version 3.0 named seven events that would require a reassessment. One has happened, and two others have moved.

**Table 17.** Status of the seven red lines issued in September 2026.

| Red line | Status | Basis |
|---|---|---|
| 1. A model judged across a novel-weapons threshold | **Triggered** | Anthropic, 21 December 2026, for the model without safeguards **[O]**[^1] |
| 2. Open-weight release at a level where a published safety gap is large | Closer | Shown for cyber, not for chemical or biological capability **[O]**[^18] |
| 3. An agent-run laboratory used for a harmful protocol | Not observed | No public case found |
| 4. Operational use of a disclosed screening weakness | Not observed | No public case found |
| 5. A confirmed AI-assisted attempt at an agent with mass-casualty potential | Not observed | No public case found |
| 6. The BWC Review Conference fails to strengthen institutions | Pending, improving | Consensus recommendations; decision in July 2027 **[O]**[^47] |
| 7. A defensive control found unsound with no process to repair it | Not triggered | A developer found a safeguard coverage shortfall, repaired it, and delayed release. The process existed, but it was internal **[O]**[^1] |

A red line should lead to action. The response to the first should be outside verification of the finding and of the safeguards, a review of weight security, and readiness for the day when comparable capability is openly available. It should not be panic or a rush to restrict ordinary biology.

### 20.3 Red lines for the next revision

1. An open-weight model is assessed at or near a novel-weapons threshold, or the weights of such a model are stolen.
2. An independent evaluator confirms, or disputes, the December determination.
3. NIST standards are not published by the end of March 2027, or no supplier list exists by the end of June 2027.
4. The BWC Review Conference ends without adopting an advisory mechanism or a compliance working group.
5. A screening or safeguard weakness is exploited in practice, not only in testing.
6. An automated laboratory is used for a harmful protocol.
7. There is a confirmed AI-assisted attempt at an agent with mass-casualty potential, or credible public evidence that a state used frontier AI in a prohibited program.

## 21. Conclusion

AI is changing WMD risk unevenly. Biological risk is the highest priority, since several barriers are weakening at once. Chemical weapons remain limited by materials and hazard, nuclear weapons by fissile material, and gene drives by time.

In 2026 three things changed. Frontier capability went from helping with known threats to, by one developer's own judgment, substituting for scarce expertise on novel ones. Safeguards improved and became the main assurance, but only for models that are served and monitored. And governance produced its first concrete advances in years: a verifiable US screening policy and consensus on a stronger BWC.

The decisive question is no longer what frontier models can do. It is whether a small number of controls, screening, safeguards, weight security, and laboratory oversight, are tested and maintained as if someone were trying to defeat them **[E]**. Some of those controls now have an owner and a deadline. The year ahead will show whether the deadlines are met before comparable capability is available to everyone.

None of this makes WMD attacks common, and policy made in fear would waste the time that existing barriers provide. That time is the most valuable asset defenders have.

---

## Appendix A: Policy Record, 2023 to 2026

**Table 18.** Main policy and evidence milestones. All rows are **[O]**.

| Date | Event | Significance |
|---|---|---|
| Oct 2023 | US Executive Order 14110 | Required federal study of AI and chemical, biological, radiological, and nuclear (CBRN) risk; revoked January 2025 |
| Nov 2023 | Bletchley Declaration | First broad international statement on frontier AI risk, naming biotechnology |
| Jan 2024 | RAND red-team study[^5] | No measurable uplift from models of the time |
| Apr 2024 | DHS report on AI and CBRN; US synthesis screening framework | Baseline US assessment; voluntary attestation as a funding condition |
| May 2025 | Executive Order 14292 | Ordered new policies on high-risk research and on screening |
| Aug 2025 | EU AI Act duties for general-purpose models | Safety and security duties for models with systemic risk |
| Oct 2025 | Screening weakness published after repair[^29] | Screening shown to need continuous testing |
| Dec 2025 | AISI Frontier AI Trends Report[^6]; EU Biotech Act proposed[^31] | Consolidated government test results; first proposed EU screening mandate |
| Jan 2026 | S. 3741 introduced[^30] | Would make US screening mandatory for all suppliers; reported by committee in November |
| Feb 2026 | International AI Safety Report[^48]; novice trial[^3] | Safeguards rising while the effect of material barriers stays uncertain; no significant gain for novices |
| Mar 2026 | OPCW advisory report on AI[^35] | First treaty-body assessment |
| May 2026 | NPT Review Conference[^37] | No consensus document, for the third time in a row |
| Jun 2026 | Fable 5 and Mythos 5 released[^7] | CB-1 but not CB-2, "much less clear" than before; broad biology safeguards |
| Jul 2026 | US high-risk life sciences policy[^27]; laboratory security tiers proposed[^34] | Limits on federal funding; a framework for automated laboratories |
| Aug 2026 | EU enforcement powers begin; genome-scale design published[^28] | Rules gain force; design capability widens |
| Sep 2026 | Threat report[^4]; verified life-sciences access[^16] | Five biological case studies; exemptions replaced by verification |
| Oct 2026 | AISI on open biological models[^19] and rebuilt tools[^20] | Data filtering and private code are weaker safeguards than hoped |
| 5 Nov 2026 | National screening policy, NSTM-6[^2] | Verification replaces self-attestation for federally funded buyers |
| 11 Dec 2026 | BWC Working Group report[^47] | Consensus recommendations for July 2027 |
| 21 Dec 2026 | Opus 5.6 system card[^1] | First CB-2 determination |

## Appendix B: Risk and Investment Priorities

**Table 19.** Comparative assessment by category **[E]**.

| Category | AI effect on knowledge barrier | Physical barriers | Detection | Trend to 2030 |
|---|---|---|---|---|
| Biological | High | Weakening | Difficult | Rising clearly |
| Chemical | Moderate | Moderate | Medium | Rising moderately |
| Nuclear | Low | Very strong | Easier | Stable |
| Radiological | Low to moderate | Moderate | Easier | Rising slightly |
| Gene drives | High | Low | Very difficult | Rising from a low base |

| Stage | AI help | Control that applies |
|-------|---------|----------------------|
| Planning and design | High | Safeguards, on served models only |
| Acquisition | Medium | **Synthesis screening, laboratory tiers, precursor and procurement controls** |
| Production | Medium | **Laboratory tiers and equipment controls** |
| Weaponization | Low to medium | Attribution and investigation |
| Delivery | Low to medium | Environmental detection and medical response |

**Figure 5.** Where AI helps an attacker and which controls apply. Bold marks the controls that bind whichever model was used and that act early enough to prevent harm. Safeguards on served models are escaped by open weights.

Investment should follow the asymmetry in Figure 5. Screening and laboratory oversight come first, because they act early and bind on every model. Environmental detection and rapid countermeasures come next, because they pay off against natural outbreaks as well. Attribution and international evidence sharing need long, steady funding. Financial and procurement analysis is inexpensive and mostly requires permission to combine existing data.

## Appendix C: Confidence in the Key Findings

**High** means that several independent sources agree. **Medium** means partial corroboration with known gaps. **Low** means limited sources and substantial extrapolation.

**Table 20.** Evidence for and against the key findings.

| Finding | Confidence | Main support | Main doubt |
|---|---|---|---|
| AI upgrades capable actors, not novices | High | Randomized trial; history of failed programs | Trial used mid-2025 models |
| Biology is the highest-risk category | High | Knowledge-intensive; weakening physical barriers | Production and delivery remain hard |
| Tacit knowledge is eroding but still matters | Medium | Troubleshooting results; laboratory automation | Little evidence from real benches |
| Nuclear weapons are best protected | High | Fissile material; inspections | State procurement may improve |
| Safeguards now carry the assurance | Medium | Developer statements; CB-2 determination | One developer; self-assessed |
| Existing facilities may be the nearer risk | Medium | Cyber capability; warnings of automated intrusions | No public case against containment or safety systems |
| Failed attempts are likelier than mass-casualty success | Medium | Historical record; compounding failure | Intent among capable actors is unknown |
| Documented misuse is mostly institution-linked | Low to medium | Five published case studies | One provider; selected cases; intent not established |
| Screening must be maintained as an adversarial system | High | Peer-reviewed result; adopted in US policy | Performance under NSTM-6 is untested |

## Appendix D: Measuring Uplift Safely

Defenders need to know whether AI helps hostile actors without running dangerous experiments. Sound studies share several features. They use harmless tasks with a structure similar to the concerning ones. They compare against internet access, not against nothing. They separate planning from physical execution. They stop short of harmful endpoints, include skilled participants as well as novices, and register their protocol in advance. Useful measures are the improvement over baseline, the rate at which expert errors are caught, time to complete, and the durability of safeguards under sustained attack.

NIST published draft practices for uplift evaluation in November 2026, with comments due 22 February 2027 **[O]**[^49]. The draft addresses effects such as productivity and is not a weapons-risk standard, but its rules on study design and reporting would improve this field. Most published CB evaluations would not meet them today **[E]**.

## Appendix E: Glossary and Further Reading

**Table 21.** Terms and abbreviations.

| Term | Meaning |
|---|---|
| AISI | UK AI Security Institute, the government body that evaluates frontier models |
| BWC, CWC | Biological and Chemical Weapons Conventions |
| CB-1, CB-2 | Anthropic thresholds for uplift toward known and novel chemical or biological weapons |
| CCL | Critical capability level, in Google's Frontier Safety Framework |
| Dual-use research | Work with legitimate aims whose results could also cause harm |
| NIST | US National Institute of Standards and Technology |
| NSTM-6 | The November 2026 US national policy on nucleic acid synthesis screening |
| OPCW | Organisation for the Prohibition of Chemical Weapons, which implements the CWC |
| Safety gap | Difference in dangerous capability before and after safeguards are removed |

US government documents issued since September 2026 often write "super intelligence (SI)" where others write AI. In those texts the term is a naming convention and not a claim about capability.

**Further reading.** On state programs and history: Alibek, *Biohazard* (1999); Miller, Engelberg, and Broad, *Germs* (2001); Tucker, *War of Nerves* (2006). On non-state use: Carus, *Bioterrorism and Biocrimes* (2001); Allison, *Nuclear Terrorism* (2004). On cyber-physical attack: Zetter, *Countdown to Zero Day* (2014). On biosecurity policy: Koblentz, *Living Weapons* (2009); National Academies, *Biodefense in the Age of Synthetic Biology* (2018).

**Related reports in this series.** *Espionage Operations* (ETRA-2026-ESP-001), *Economic Actors* (ETRA-2025-AEA-001), *Financial Integrity* (ETRA-2025-FIN-001), *Institutional Erosion* (ETRA-2026-IC-001), and *Political Targeting* (ETRA-2026-PTR-001).

## Appendix F: Using and Citing This Report

When quoting a finding, include its epistemic marker, pair claims about capability with the matching barrier, and describe probabilities as subjective priors. Do not add technical detail to an excerpt. The report is public and licensed under MIT / Unlicense; the current version is at <https://github.com/AndrewAltimit/template-repo>.

It is published for defensive policy research and education. The author offers no guidance, consultation, briefing, or advisory service on any topic covered here, whatever compensation is offered, and may leave correspondence unanswered. Nothing here endorses or facilitates unlawful use.

## Appendix G: Revision History

| Version | Date | Changes |
|---|---|---|
| 4.0 | December 2026 | Research from mid-September to 22 December 2026: the first CB-2 determination, NSTM-6, the BWC Working Group's consensus report, committee approval of S. 3741, and AISI findings on open models. **Probabilities:** C from 30-35% to 25-30%; E from 10-20% to 15-25%; A, B, D, and F held with new reasons. Conditional values were restated on the grid, with C and E moved one step in line with their priors. **Corrected:** the September threat report was read as evidence of non-state attempts, but its biological cases mainly involve institution-linked researchers with no claimed intent; the BWC process was described as deadlocked; BioForge was described as a working demonstration, but it has been tested only in simulation. **Added:** the February 2026 randomized novice trial, which version 3.0 missed. **Removed:** sample alert thresholds, attack scenarios, and lists of evasion methods, to hold the text at policy level. **Positions:** independent evaluation raised to Critical and weight security added as Critical; the two readings of the CB-2 plateau retired. Restructured and shortened. |
| 3.0 | September 2026 | Added screening as an adversarial system, genome-scale design, the deployment-layer argument and safety gap, laboratory tiers, evaluation integrity, and red-line tracking. C from 25-30% to 30-35%; E restated as 10-20% from a 15% point estimate. Adopted the shared calibration policy. |
| 2.1 | July 2026 | Mid-2026 model and policy refresh, CB-1/CB-2 framework, footnoted citations, a single risk equation, corrected provenance statement. |
| 2.0 | February 2026 | Counterarguments, sensitivity analysis, indicators, and links to the series. |
| 1.0 | 2025 | First release. |

## References

Entries marked (secondary) were read through press or third-party reporting. Entries marked † are carried from version 3.0; the page could not be opened for this revision, and only bibliographic details or secondary reports were checked.

[^1]: Anthropic, "System Card: Claude Opus 5.6 and Sonnet 5.6," 21 December 2026, Sections 2.2 and 2.3. <https://www.anthropic.com/document/claude-opus-5-6-sonnet-5-6-system-card>
[^2]: The White House, "National Policy for Nucleic Acid Synthesis Screening" (NSTM-6), 5 November 2026. <https://www.whitehouse.gov/wp-content/uploads/2026/11/NSTM-6-NASS-Policy.pdf>
[^3]: S. Z. Hong et al., "Measuring Mid-2025 LLM-Assistance on Novice Performance in Biology," arXiv:2602.16703, 18 February 2026. <https://arxiv.org/abs/2602.16703>
[^4]: Anthropic, "Threat Intelligence Report: September 2026," 10 September 2026, section on biological misuse. <https://www.anthropic.com/threat-intelligence-report-september-2026>
[^5]: C. A. Mouton, C. Lucas, and E. Guest, *The Operational Risks of AI in Large-Scale Biological Attacks: Results of a Red-Team Study*, RAND, RR-A2977-2, 25 January 2024. <https://www.rand.org/pubs/research_reports/RRA2977-2.html>
[^6]: UK AI Security Institute, *Frontier AI Trends Report*, December 2025. <https://www.aisi.gov.uk/frontier-ai-trends-report>
[^7]: Anthropic, "System Card: Claude Fable 5 and Claude Mythos 5," 9 June 2026. <https://www.anthropic.com/document/claude-fable-5-mythos-5-system-card>
[^8]: Global Network on Extremism and Technology, "From Lab Expertise to Chat Interface: The New Risk of Toxin-Level Attacks," 12 August 2026, citing Indago Technologies (secondary). Arrest and charge dates are carried from version 3.0 press reporting and were not rechecked. <https://gnet-research.org/2026/08/12/from-lab-expertise-to-chat-interface-the-new-risk-of-toxin-level-attacks/>
[^9]: Anthropic, "System Card: Claude Fable 5.1 and Claude Mythos 5.1," 1 September 2026. <https://www.anthropic.com/document/claude-fable-5-1-mythos-5-1-system-card>
[^10]: Anthropic, "System Card: Claude Opus 5.5," 22 September 2026. <https://www.anthropic.com/document/claude-opus-5-5-system-card>
[^11]: Anthropic, "System Card: Claude Fable 5.2 and Claude Mythos 5.2," 9 November 2026, Section 2.2.5. <https://www.anthropic.com/claude-fable-5-2-mythos-5-2-system-card>
[^12]: OpenAI, "GPT-5.6 System Card," 9 July 2026. <https://deploymentsafety.openai.com/gpt-5-6>
[^13]: OpenAI, "GPT-6.2 System Card," 17 November 2026. <https://deploymentsafety.openai.com/gpt-6-2-astra-sol>
[^14]: OpenAI, "GPT-6.3 Astra System Card," 11 December 2026. <https://deploymentsafety.openai.com/gpt-6-3-astra>
[^15]: Google DeepMind, model cards for Gemini 4 Argon, Gemini 4 Hydrogen, Gemini 4 Neon, and Gemini Helium, October to December 2026. <https://deepmind.google/models/model-cards/>
[^16]: Anthropic, "Life Sciences Verification Program," 17 September 2026. <https://www.anthropic.com/news/life-sciences-verification-program>
[^17]: Google, "Developing Gemini 4 Argon responsibly and safely," 13 October 2026. <https://blog.google/innovation-and-ai/technology/safety-security/gemini-4-model-safety-security/>
[^18]: UK AI Security Institute, "Kimi K3.1 Pro performs comparably to Claude Mythos 5 on our new cyber ranges," 8 December 2026. <https://www.aisi.gov.uk/blog/kimi-k3-1-pro-performs-comparably-to-claude-mythos-5-on-our-new-cyber-ranges>
[^19]: UK AI Security Institute, "Pretraining data filtering in open-weight biological models," 26 October 2026. <https://www.aisi.gov.uk/blog/pretraining-data-filtering-in-open-weight-biological-models>
[^20]: UK AI Security Institute, "Can AI coding agents rebuild biological AI tools from a paper?" 26 October 2026. <https://www.aisi.gov.uk/blog/can-ai-coding-agents-rebuild-biological-ai-tools-from-a-paper>
[^21]: A.-K. Dombrowski et al., "The Safety Gap Toolkit: Evaluating Hidden Dangers of Open-Source Models," arXiv:2507.11544, 2025. <https://arxiv.org/abs/2507.11544>
[^22]: E. Wallace et al., "Estimating Worst-Case Frontier Risks of Open-Weight LLMs," arXiv:2508.03153, 2025. <https://arxiv.org/abs/2508.03153>
[^23]: A. K. Cronin, *Power to the People: How Open Technological Innovation Is Arming Tomorrow's Terrorists*, Oxford University Press, 2020.
[^24]: M. Polanyi, *Personal Knowledge*, University of Chicago Press, 1958; *The Tacit Dimension*, 1966.
[^25]: N. Bostrom, "Information Hazards: A Typology of Potential Harms from Knowledge," *Review of Contemporary Philosophy* 10, 2011.
[^26]: N. Bostrom, T. Douglas, and A. Sandberg, "The Unilateralist's Curse and the Case for a Principle of Conformity," *Social Epistemology* 30(4), 2016.
[^27]: White House Office of Science and Technology Policy, "United States Government Policy for Stopping High-Risk Life Sciences Research," 20 July 2026.† Its date and role are confirmed in NSTM-6.
[^28]: "Generative design of bacteriophages with genome language models," *Science*, 6 August 2026, doi:10.1126/science.aec2657.† <https://doi.org/10.1126/science.aec2657>
[^29]: B. J. Wittmann et al., "Strengthening nucleic acid biosecurity screening against generative protein design tools," *Science* 390, 82-87, 2 October 2025.† <https://doi.org/10.1126/science.adu8578>
[^30]: S. 3741, Biosecurity Modernization and Innovation Act of 2026, 119th Congress, introduced 29 January 2026, reported with an amendment 20 November 2026 (Senate Calendar No. 728). <https://www.congress.gov/119/bills/s3741/BILLS-119s3741rs.htm>
[^31]: European Commission, proposal for a European Biotech Act, COM(2025) 1022, 16 December 2025; European Parliament procedure file 2025/0406(COD), read 22 December 2026. <https://oeil.europarl.europa.eu/oeil/en/procedure-file?reference=2025/0406(COD)>
[^32]: UK Department for Science, Innovation and Technology, "UK screening guidance on synthetic nucleic acids," 8 October 2024. <https://www.gov.uk/government/publications/uk-screening-guidance-on-synthetic-nucleic-acids>
[^33]: International Biosecurity and Biosafety Initiative for Science (IBBIS), "Global DNA Synthesis Map," read 22 December 2026. <https://ibbis.bio/our-work/global-dna-synthesis-map/>
[^34]: M. D. Smith et al., "Automated Laboratory Security Tiers: a framework for evaluating and mitigating biosecurity risks from latent capabilities," *Frontiers in Microbiology* 17, 15 July 2026.† <https://doi.org/10.3389/fmicb.2026.1832401>
[^35]: OPCW Scientific Advisory Board, Final Report of the Temporary Working Group on Artificial Intelligence, 3 March 2026.†
[^36]: UK statement to the 31st session of the Conference of the States Parties of the OPCW, 23 November 2026. <https://www.gov.uk/government/speeches/statement-to-the-31st-session-of-the-conference-of-the-states-parties-of-the-opcw>
[^37]: L. Flatoff and D. G. Kimball, "2026 NPT Review Conference Stymied by Disputes," *Arms Control Today*, June 2026. <https://www.armscontrol.org/act/2026-06/news/2026-npt-review-conference-stymied-disputes>
[^38]: CP24, "UN conference urges nuclear nations to ensure human control of all weapons, warning of AI use," 4 December 2026 (secondary). <https://www.cp24.com/news/world/2026/12/04/un-conference-urges-nuclear-nations-to-ensure-human-control-of-all-weapons-warning-of-ai-use/>
[^39]: FBI Internet Crime Complaint Center, public service announcement I-120526-PSA, 5 December 2026. <https://www.ic3.gov/PSA/2026/PSA261205>
[^40]: J. V. Parachini, A. Prieto, and A. Williams, "Technology to attribute mysterious outbreaks already exists. The political will to enable it doesn't," *Bulletin of the Atomic Scientists*, December 2026. <https://thebulletin.org/2026/12/technology-to-attribute-mysterious-outbreaks-already-exists-the-political-will-to-enable-it-doesnt/>
[^41]: S. Maheshwari and J. O'Brien, "Evaluation Awareness: Why Frontier AI Models Are Getting Harder to Test," Institute for AI Policy and Strategy, 31 March 2026. <https://www.iaps.ai/research/evaluation-awareness-why-frontier-ai-models-are-getting-harder-to-test>
[^42]: Anthropic, "Policy principles for embedding independent evaluators in frontier AI companies," 15 December 2026. <https://www.anthropic.com/news/policy-principles-embedded-evaluators>
[^43]: Anthropic, "Introducing Claude Opus 5.6 and Claude Sonnet 5.6," 21 December 2026. <https://www.anthropic.com/claude-opus-5-6-and-sonnet-5-6>
[^44]: Reed Smith, "EU AI Act: the AI Office sends its first requests for information to leading AI providers," 26 October 2026 (secondary). <https://www.reedsmith.com/our-insights/blogs/technology-law-dispatch/102o6as/eu-ai-act-the-ai-office-sends-its-first-requests-for-information-to-leading-ai/>
[^45]: Davis Wright Tremaine, "NY Overhauls Transparency and Governance Requirements for Frontier AI Developers," 14 April 2026 (secondary). <https://www.dwt.com/blogs/artificial-intelligence-law-advisor/2026/04/ny-overhauls-frontier-ai-transparency-law>
[^46]: US Bureau of Industry and Security, "Addressing Remote Access to Advanced Semiconductors," interim final rule, FR Doc. 2026-23529, 19 November 2026. <https://public-inspection.federalregister.gov/2026-23529.pdf>
[^47]: UN Institute for Disarmament Research, "States Parties Reach Consensus on Recommendations to Strengthen the Biological Weapons Convention," 22 December 2026. <https://unidir.org/states-parties-reach-consensus-on-recommendations-to-strengthen-the-biological-weapons-convention/>
[^48]: *International AI Safety Report 2026*, chaired by Y. Bengio, 3 February 2026. <https://internationalaisafetyreport.org/publication/international-ai-safety-report-2026>
[^49]: NIST, "Toward Best Practices for Evaluating SI-Driven Uplift" (draft SP 2400-801), 24 November 2026. <https://www.nist.gov/news-events/news/2026/11/toward-best-practices-evaluating-si-driven-uplift>
