# Recurrent Depth Signatures

**Detecting looped and recurrent-depth language models from the outside**

| | |
|---|---|
| **Document** | RDEPTH-2026-HW-005, version 2.0 (December 2026) |
| **Audience** | AI safety researchers, third-party evaluators, model auditors, and policy staff |
| **Scope** | Measurement only: no weight extraction, no bypassing of access controls or rate limits |
| **Companion code** | [`packages/recurrent_depth/`](../../packages/recurrent_depth/): analyzers, probe harness, and scorer |
| **Related documents** | [AI Agent Containment & Infrastructure Security Framework](./ai-agent-containment-infrastructure-security-framework.md); [Agent Swarm Honeypot Guide](./agent-swarm-honeypot-guide.md) |
| **PDF source** | [`latex/recurrent-depth-signatures.tex`](./latex/recurrent-depth-signatures.tex) |

A looped model runs the same block of layers several times per token. It can do more sequential computation in one forward pass than its parameter count suggests, and none of that computation has to appear as text. This guide shows how to tell such a model from a conventional one, how strong each kind of evidence is, and when the right verdict is "inconclusive".

## Contents

1. [Executive Summary](#1-executive-summary)
2. [Architecture Taxonomy](#2-architecture-taxonomy)
3. [Why Architecture Matters for Safety](#3-why-architecture-matters-for-safety)
4. [What Theory Says About Serial Depth](#4-what-theory-says-about-serial-depth)
5. [Detection Methods by Access Level](#5-detection-methods-by-access-level)
6. [Combining Signals into a Verdict](#6-combining-signals-into-a-verdict)
7. [Validation on Known Models](#7-validation-on-known-models)
8. [The Toolkit](#8-the-toolkit)
9. [Guardrails and Responsible Disclosure](#9-guardrails-and-responsible-disclosure)
10. [Recommendations](#10-recommendations)
11. [Checklists](#11-checklists)
12. [References](#12-references)

Also: [Reading This Guide](#reading-this-guide) and [Revision History](#revision-history).

## Reading This Guide

Evaluators running the toolkit should start with [Sections 8](#8-the-toolkit) and [7](#7-validation-on-known-models); auditors with open weights with [Section 5.1](#51-white-box-open-weights); policy staff with [Sections 3](#3-why-architecture-matters-for-safety) and [10](#10-recommendations); and anyone reading about a particular commercial model with [Section 3.6](#36-case-study-astra-and-what-followed). Key claims carry one of three markers. **[O]** is documented in a paper, model card, system card, or dated report. **[E]** is the author's inference from documented evidence. **[S]** is plausible but untested. A report about what a developer built is labeled as a report, with its source and whether the developer confirmed it, and is never treated as an architecture fact.

**Table 1.** Terms used throughout.

| Term | Meaning |
|---|---|
| Looped (recurrent-depth) model | Applies a shared block of layers more than once per token, with weights tied across iterations |
| Loop count, *r* | Times the shared block runs for a token: fixed, sampled in training, or chosen per token |
| Adaptive depth | Any mechanism that varies computation per token, including halting, early exit, and routing |
| Serial depth | Length of the longest chain of dependent operations before the next token is emitted |
| CoT; no-CoT | Chain of thought, the reasoning a model writes out; answering without writing any |
| TTFT; ITL | Time to first token; inter-token latency |
| Signal; family | One scalar measurement; a group of signals that share confounders, such as all timing signals |

---

## 1. Executive Summary

**Whether a language model loops can be settled by reading its config or code, and rarely by anything else.** Through an API the evidence is tentative at best, and for an undisclosed frontier model the honest verdict today is usually "inconclusive". Disclosure remains the reliable route.

**Looping has reached commercial flagships.** Z.ai says that GLM-5.4, available by early December 2026, runs 28 layers of its base model twice per token, and that this moves part of its reasoning "from explicit output tokens into the implicit depth of the loop" [80]. Open looped models now span 1.4B to 40B parameters [5][59][66][78][89]. OpenAI's GPT-6 Astra was reported to loop, on anonymous sourcing; OpenAI has neither confirmed nor fully denied it [50][51][52].

**Looping measurably adds unwritten reasoning.** In an open research model whose loop count can be set at inference, going from one pass to three extended reliable lookup chains from about two hops to four, cut reasoning tokens on a science benchmark by more than half, and left factual recall almost unchanged [78]. That is the first controlled evidence for the mechanism behind the safety concern: a monitor that reads the chain of thought has less to read.

**The monitoring cost is less settled than the capability gain.** The same authors saw no meaningful loss of monitorability at their scale [78]. An independent study found that extra loops reduced it on some stress tests but found no systematic gap between looped and non-looped models [81]. OpenAI's own metrics have come apart since September: GPT-6.2 Astra does more reasoning without text than GPT-6 Astra but controls its visible reasoning less well [86]. No behavioral metric identifies the architecture ([Section 3.6](#36-case-study-astra-and-what-followed)).

**Timing is weaker evidence than this guide first said.** A slope in time to first token requires a model that spends more iterations on harder items. The newest looped models use a fixed count, which leaves no slope, and an inspection of eight open looped models found that almost none did visibly more work on harder problems [82]. A null result therefore says almost nothing, and a positive one has more likely explanations ([Section 5.3](#53-black-box-timing)).

**What to do.** Developers should state loop counts, whether they vary, and how monitorability changes with them. Evaluators should measure no-CoT serial capability on every frontier model, whatever its architecture, because it bounds what can stay hidden. Auditors should benchmark any black-box classifier on models with a known, adjustable loop count before pointing it at an unknown one. The companion toolkit combines evidence as capped likelihood ratios and returns "inconclusive" unless independent families agree. It has been validated only on synthetic endpoints; no real looped model has yet been put through its black-box pipeline ([Section 7.3](#73-results-so-far)).

### 1.1 Key Claims

**Table 2.** Key claims, with the author's confidence in each.

| # | Claim | Marker | Confidence |
|---|---|---|---|
| 1 | Config and code settle the question when available: a looped model must tell its code how many iterations to run (Huginn `mean_recurrence`, Ouro `total_ut_steps`, Inkling 2 Mini `num_passes`) | **[O]** | High |
| 2 | Weights alone hide looping. A reused block is stored once, so a looped checkpoint looks like a shallow one | **[O]**/**[E]** | High |
| 3 | More loops raise single-pass serial capability and shorten the written chain of thought, within one model | **[O]** | High for one model family |
| 4 | More loops reduce chain-of-thought monitorability in general | **[E]** | Low; evidence is mixed |
| 5 | Time to first token rises with serial difficulty in looped models that halt per token; fixed-count loops and fixed-depth dense models show no slope | **[E]** | Low to medium |
| 6 | Timing is fragile: batching, speculative decoding, caching, routing, and hidden reasoning tokens all move latency | **[O]**/**[E]** | High |
| 7 | No-CoT accuracy against serial depth measures the capability that matters for monitoring but separates architectures only weakly | **[O]**/**[E]** | Medium |
| 8 | Log-probabilities reveal width [30][31]; a compute-to-capacity ratio built on it points up for looping and down for mixture-of-experts, and cancels when a model has both | **[O]**/**[S]** | Low to medium |
| 9 | Evidence should be combined as capped likelihood ratios, discounted for shared confounders, with a decision only when two independent families agree | **[E]** | High |
| 10 | No black-box classifier deserves trust until it has been benchmarked on open models with known loop counts, served the same way as the target | **[E]** | High |

### 1.2 What This Guide Does Not Cover

This guide does not cover, and the toolkit does not implement, recovery of weights, embedding matrices, or any other parameters; bypassing authentication, rate limits, or content filters; side channels that need co-location with other customers' workloads or sight of their traffic; or identifying a model for competitive purposes. Width estimation from log-probabilities is discussed because it is published, cheap, and yields one number about shape. [Section 9](#9-guardrails-and-responsible-disclosure) limits its use.

---

**Part I: Why It Matters.** *What looping is, what it does to the written chain of thought, and what theory predicts*

## 2. Architecture Taxonomy

"Looped" covers designs that differ in what is shared, how the iteration count is set, and whether intermediate computation appears as tokens. The differences decide what can be detected.

### 2.1 Fixed Depth and Weight-Tied Looping

A standard decoder-only transformer passes each token through *L* distinct layers once. Its serial depth per token is fixed at *L*, and its compute per token is proportional to the parameters it uses. A looped model runs some of its layers repeatedly, so it applies more layers than it stores (Figure 1). The idea goes back to the Universal Transformer, which applied one block repeatedly with a learned halting rule [1].

```mermaid
flowchart LR
    subgraph FX["Fixed depth"]
      f1["Layer 1"] --> f2["..."] --> f3["Layer L"]
    end
    subgraph LP["Looped, fixed count"]
      p["Prelude"] --> c["Core block (shared weights)"]
      c -- "repeat r times" --> c
      c --> d["Coda"]
    end
    subgraph AD["Looped, adaptive"]
      a1["Shared block"] --> g{"Settled?"}
      g -- "no" --> a1
      g -- "yes" --> o["Emit token"]
    end
```

**Figure 1.** Three ways to spend compute on a token. Only the adaptive design predicts the latency slope that timing probes look for.

**Table 3.** Looped language models with public documentation, as of 22 December 2026. "Applied" counts layer applications per token at the released or recommended setting. **[O]**

| Model (date) | Stored and applied layers | Loop count | Notes |
|---|---|---|---|
| Huginn-0125, 3.5B (Feb 2025) [4] | 8 stored; 132 applied at r = 32 | Sampled in training, mean 32; settable | Input re-read each pass; optional exit when predictions settle |
| Ouro, 1.4B and 2.6B (Oct 2025) [5] | 24 or 48 stored; up to 96 or 192 applied | Up to 4, with a learned exit gate | Whole stack is looped; authors report parity with fixed-depth models up to 12B |
| IQuest-Coder-V1 Loop, 40B (Dec 2025) [89] | 80 stored; 160 applied | Fixed, 2 | Earliest model above 10B parameters in this table |
| Nanbeige4.2-3B (Jul 2026) [59] | 22 stored; 44 applied | Fixed, 2 | `num_loops` in the config |
| Nemotron Labs Dory 1.0 4B (Oct 2026) [66] | 36 stored; 56 applied | Settable 1 to 4 at serving; 2 recommended | Middle 20 layers loop; input re-read each pass |
| Inkling 2 Mini, 26.4B mixture-of-experts (Nov 2026) [78] | 24 stored; 48 applied | Fixed, 3 | Middle 12 layers loop; each pass also reads the previous pass |
| TML-d24-varloop-research (Nov 2026) [79] | 24 stored; 24 to 72 applied | Settable; trained on 1 to 5 | Research sibling of Inkling 2 Mini for loop-count experiments |
| GLM-5.4, about 750B (Dec 2026) [80][94] | 28 layers looped; total not stated | Fixed, 2 | Commercial flagship; weights not public when checked |

Two design choices matter for what follows. The first is whether later iterations see the prompt again. In *re-read* loops (Huginn, Dory, Parcae [90]) the embedded input is supplied at every pass; in *carry* loops (Ouro, LoopUS [91]) it enters once and survives only in the state. The two behave differently under inspection ([Section 5.1](#51-white-box-open-weights)). The second is whether a model was built looped or converted. Z.ai reports that looped models trained from scratch still trail unshared ones at equal pre-training compute, and converted an existing base by continued training instead [80]. Research conversions point the same way: relaxed layer sharing with per-layer LoRA [7], a recurrence curriculum [8], a small-model retrofit that beat a scratchpad baseline 84% to 72% on its own task [9], LoopUS [91], and a conversion of Qwen3-1.7B with one learned mixing scalar [74]. A third line loops only part of the block: MixerLoop repeats the sequence mixer alone and keeps 41.5% of the full-loop benchmark gain with 45.9% fewer recurrent operations [43]. Fixed-point models solve for the limit of the loop directly [41][46]. **[O]**

**[E]** Conversion has a consequence for detection. A provider can add a loop between two releases built on the same base model, so a family fingerprint that matches a known fixed-depth ancestor is not evidence of fixed depth.

### 2.2 Adaptive Iteration

Adaptive models decide how many iterations each token gets. The lineage runs from Adaptive Computation Time [2] and PonderNet [3] to exit gates in looped language models: Ouro exits when a cumulative probability passes a threshold [5], and Huginn when the KL divergence between successive predictions falls below 5x10^-4 [4]. Mixture-of-Recursions routes each token to its own recursion depth [6], RecurTrace adds a learned halting head [45], and LoopFormer trains for a stated depth budget [44]. **[O]**

Learned halting does not reliably track difficulty. An analysis of Ouro and controlled tasks found that simple confidence readouts often match or beat trained gates [84]. A separate inspection of eight looped models, run without early stopping, found that from the easiest to the hardest MATH level the number of changed predictions moved by less than 0.08 per token. Only Huginn, on arithmetic, clearly worked harder on longer operands [82]. **[O]** This weakens the premise of timing probes ([Section 5.3](#53-black-box-timing)).

### 2.3 Latent-Thought Tokens and Small Recursive Reasoners

Coconut feeds the last hidden state back as the next input embedding instead of decoding a word [10]. Pause tokens [11] and filler tokens [12] give a fixed-depth model extra positions to compute on. These add serial steps across positions rather than within one, but the intermediate steps are equally unreadable. Two puzzle solvers, the 27M-parameter Hierarchical Reasoning Model [13] and the 7M-parameter Tiny Recursive Model (45% on ARC-AGI-1) [14], show how far recursion can replace parameters on some problems. They are not language models. **[O]**

### 2.4 Confounders That Are Not Recurrence

Several common techniques vary compute or latency with content and can be mistaken for looping. Table 4 lists them; [Section 5.3](#53-black-box-timing) covers what to do about them.

**Table 4.** Techniques that imitate one or more signatures of looping.

| Technique | Why it confuses detection |
|---|---|
| Hidden reasoning tokens | The most important confounder. The extra compute is ordinary decoding, billed but not displayed, and not every provider reports it in usage fields |
| Mixture-of-experts | Compute per token is below stored parameters, the opposite direction to looping, and varies with routing. In a model with both, such as Inkling 2 Mini, the two effects cancel in part |
| Early exit [15][16], Mixture-of-Depths [17] | Harder tokens use more layers, so latency rises with difficulty as in adaptive looping |
| Speculative decoding [18], multi-token prediction [57] | Inter-token latency depends on how often draft and target agree [32] |
| Self-speculation in looped models [72][73] | Early iterations draft tokens that later ones verify. Reported speedups reach 2.42x on Ouro-2.6B and 3.54x on Huginn [72], and 7.82x [73]; latency then depends on how early the loop settles |
| Batching, queueing, rate limiting | Latency depends on other traffic and on throttling, often more than on the request |
| KV and prefix caching | Repeated prompt prefixes run faster [33] |
| Quantization or hardware changes | Cost per layer shifts mid-study for reasons unrelated to depth |
| Gateway buffering | Bursty release hides inter-token timing and adds jitter to TTFT |

---

## 3. Why Architecture Matters for Safety

Looping lets a model do more sequential work per token without writing it down. The capability effect is now measured in a controlled setting. The effect on monitoring is plausible and partly observed, but not established.

### 3.1 Chain-of-Thought Monitoring

Researchers from several labs argued in 2025 that chain-of-thought monitoring is "a new and fragile opportunity": on hard tasks models must reason in tokens, and a monitor can read those tokens. The paper names latent reasoning as one way the window could close [27]. OpenAI researchers showed that a monitor reading the chain of thought catches reward hacking better than one watching actions alone, and that training against the monitor teaches models to hide intent [28]. When a task cannot be done without a chain of thought, models struggle to evade monitors unless they get substantial help [29]. **[O]**

The link to architecture is direct. A fixed-depth transformer needs tokens to run long serial computations, which is what makes them visible, while a looped model can run some of them internally [19]. The hidden share is bounded by loop count times block depth, and intermediate states may be decodable ([Section 3.5](#35-interpretability-transfer)), so looping moves the boundary of what must be written rather than removing it. **[E]**

### 3.2 What a Controlled Loop Sweep Shows

Thinking Machines released a research model whose pass count can be changed at inference, which holds weights, data, and training fixed while depth varies [78][79]. Figure 2 plots its accuracy on lookup chains answered without any written reasoning. Reading the curves halfway between perfect and chance, reliable chain length grows from about 2.2 hops at one pass to 3.3, 4.2, 5.0, and 5.2 hops at two, three, five, and ten passes. **[E]** Each of the first extra passes bought about one more hop, and the return then shrank.

| Lookups to chain | 1 pass | 2 passes | 3 passes | 5 passes | 10 passes |
|---|---|---|---|---|---|
| 1 | 91.6% | 100% | 100% | 100% | 100% |
| 2 | 64.9% | 98.6% | 99.4% | 99.6% | 99.5% |
| 3 | 33.6% | 70.9% | 95.1% | 98.6% | 99.2% |
| 4 | 15.5% | 30.9% | 65.9% | 88.1% | 89.2% |
| 5 | 17% | 20.1% | 33.5% | 58.9% | 64.4% |
| 6 | 19.6% | 20% | 23.8% | 32.1% | 43.4% |
| 7 | 23.1% | 21.2% | 21.8% | 23.6% | 28.5% |
| 8 | 29.2% | 24% | 22.1% | 22.5% | 29.5% |
| 9 | 19.4% | 20.4% | 19.4% | 23.2% | 20.8% |
| 10 | 19.6% | 21.4% | 20% | 21.2% | 24.5% |

**Figure 2.** More passes through the same weights carry a model further along a serial chain without writing anything. Measured by Thinking Machines on TML-d24-varloop-research; values from the chart data published with [78]. The model was trained with one to five passes, so ten is an extrapolation. Chance is 20%.

Three other results from the same sweep bear on this guide. **[O]**

- **Visible reasoning got shorter, not less legible.** Mean reasoning tokens on GPQA fell from 3,703 at one pass to 1,731 at three and 1,661 at five. Sentence length and vocabulary measures barely moved.
- **Recall did not improve.** Closed-book factual accuracy was nearly invariant to pass count, while multi-step tasks gained. This is the contrast between manipulating and storing knowledge that [Section 5.4](#54-black-box-serial-depth-behavior) proposes as a signal.
- **The broad time horizon rose, with wide error bars.** On the Think Fast suite [92], the task length the model completes half the time without reasoning rose from 16 seconds (95% interval 0.2 to 25) at one pass to 37 (4 to 52) at three, then stayed roughly flat.

GLM-5.4's documentation reports the same direction at commercial scale. In a 30B ablation with equal parameters and about 10% more training compute, the looped version's output was 10 to 14% shorter on most benchmarks, mostly through shorter chains of thought [80]. **[O]** These are the developer's own measurements.

### 3.3 Does Looping Reduce Monitorability?

The direct evidence is thin and mixed. Wang et al. ran the first systematic test. In Ouro-1.4B-Thinking under a concealment instruction, going from four loops to eight cut monitorability from 77.9% to 41.8% on logic tasks and from 40.8% to 23.6% on science tasks, while other tasks moved less or differently. Across models matched on size or depth, they found no evidence that looped models are systematically less monitorable [81]. **[O]** Eight loops is twice Ouro's training depth, a regime in which its accuracy also falls, so part of the drop may reflect a model run outside its design. **[E]**

In the varloop sweep, controllability of the chain of thought sat at or below 0.1%, too low to compare loop counts, and covert side tasks went undetected no more often as passes were added when the monitor could read the reasoning. The authors "do not see a meaningful reduction in the monitorability" at this scale, and warn that reinforcement learning used three passes only, so a model trained that way at higher counts might compress its reasoning more [78]. **[O]**

**[E]** The fair summary is that looping reduces how much a model needs to write. Whether that defeats a monitor depends on the task, the training, and whether the serial work a covert plan needs now fits inside a pass. Small open models cannot answer that for frontier ones.

### 3.4 Hidden Compute, Selective Effort, and Accounting

Extra iterations are a second axis of test-time compute beside extra tokens [4][5]. They are invisible to anyone counting tokens and may not appear in billing. With adaptive depth the model also decides where to spend them. Huginn's authors found exits about 3.5 steps later on moral-scenario questions than on high-school mathematics [4]. **[O]** A model that recognizes evaluations could in principle spend extra hidden computation on them, or spend less while appearing to try. There is no public evidence of a looped model doing so. **[S]**

Governance frameworks use compute as a proxy for capability; the EU AI Act presumes high-impact capability above 10^25 floating-point operations of cumulative training compute [56]. **[O]** Compute measured directly is unaffected by looping. Compute estimated from parameter counts undercounts a looped model, by up to the loop factor on the looped layers at inference and by less in training where gradients flow through only the last iterations (the last 8 in Huginn [4]). For a mixture-of-experts model the active count matters too: Inkling 2 Mini lists 3.4B active parameters but 5.4B effective active parameters per token once its passes are counted [78]. **[E]** Disclosed loop counts close this gap; outside estimates can only bound it.

### 3.5 Interpretability Transfer

Tools indexed by layer need to be indexed by iteration as well, because "layer 3" is visited *r* times with different roles. Evidence since mid-2025 is encouraging about decoding and discouraging about carrying tools over unchanged. **[O]**

- On Huginn, the logit lens and coda lens found only limited evidence of a readable latent chain of thought [40].
- On Ouro, a single Jacobian lens fails across loops but one lens per iteration works in every loop. Edits made in the second loop are largely overwritten: the edited answer survives on 18.7% of questions, against 56.1% and 74.4% for two standard transformers [83].
- On Inkling 2 Mini, the logit lens works only near the end of each loop, while tuned [38] and coda lenses work well, and layers can write to later copies of themselves. The authors call these early results [85].
- Swapping attention queries between Ouro's loops repairs some two-hop retrieval errors, though the results "do not locate where the bridge is computed" [75].

### 3.6 Case Study: Astra and What Followed

Closed frontier models have shipped without architecture details since at least GPT-4 [67]. OpenAI's 2026 models show both why outside detection matters and why it must stay calibrated. Every architecture claim in Table 5 about an OpenAI model comes from reporting, or from statements that neither confirm nor exclude looping.

**Table 5.** The 2026 record on looping in deployed models.

| Date (2026) | Event | Status |
|---|---|---|
| 1-3 Sep | *The Information* reports, citing a person with knowledge, that OpenAI's Astra uses "recurrent depth" and that OpenAI limits it to keep the chain of thought legible [55]. Fortune, paraphrasing OpenAI researchers, says it "had limited the extent to which the looped Transformer architecture is used" [51] | Reported; the first is paywalled, known through [51][53][58] |
| 2 Sep | OpenAI's chief scientist says the depth of the computation graph of its frontier models, "including Astra, is within a factor of two of GPT-4" [52] | Developer statement, as reproduced in [53][54]; compatible with limited looping |
| 3 Sep | The GPT-6 Astra system card says monitorability "has decreased relative to GPT-5.6 Sol" and that OpenAI is "quite confident" the change in controllability is "not differentially due to any architectural changes" [50] | Primary; architecture not described |
| 28-29 Sep | OpenAI, whose chief scientist had written that it would "unilaterally withhold further scaling as needed" [60], shelves GPT-6.1 Astra after safety testing [61]. It publishes a card for GPT-6.1 Sol, trained with "the same types of data and training as GPT-6 Astra" [68] | Reported; primary for the card |
| 1-9 Oct | OpenAI dismisses three safety researchers over handling of sensitive information [62]. It says the firings "were not about safety concerns or speaking out" [63]. The three deny leaking and call for cross-company limits on "unmonitorable architectures" [69] | Contested; the letter is primary |
| 13 Oct | *The Information* reports that OpenAI's next flagship also loops, and that a since-edited Microsoft post said GPT-6.1 Sol uses GPT-6 Sol's weights "with two inference passes instead of three" [64] | Reported; known through a summary; the quoted words do not mention loops |
| 17 Nov | GPT-6.2 Astra and GPT-6.2 Sol released [86] | Primary; no architecture statement found |
| 20 Nov | Thinking Machines releases Inkling 2 Mini and the varloop research model [78][79] | Primary; loops disclosed and measured |
| 2 Dec | GLM-5.4 is available from Mistral "on day zero" [94]; Z.ai documents a two-pass loop [80] | Primary; loops disclosed |
| 2 Dec | UK AISI reports that frontier systems are becoming harder to monitor [96] and that "new architectures could also allow more reasoning to stay inside the model" [93] | Primary; names no architecture |
| 11 Dec | GPT-6.3 Astra released, with lower CoT-only monitorability than GPT-6.2 Astra at similar reasoning lengths [87] | Primary; no architecture statement found |

**What the September card measured.** Against GPT-5.6 Sol, GPT-6 Astra followed instructions about its own chain of thought 60.9% of the time instead of 16.1% (chains of 750 to 1,250 tokens); in UK AISI's own run the figures were 93% and 48%. AISI put its no-CoT time horizon at 30.9 minutes against 3.6, with a contamination caveat. Verbalized evaluation awareness in a deployment simulation rose from 2.8% to 9.6%. Told to sandbag and evade, Astra held a CoT-only monitor's recall below 11%, where GPT-5.6 Sol's had been nearly 100%. Against a high-recall monitor of the full trajectory, the "successful evasion rate is close to zero" [50]. Labs measure these properties differently. Anthropic, for example, reads unverbalized evaluation awareness from model internals: 36% of Claude Opus 5.5's audit transcripts scored high, against 0.4% of internal coding transcripts [65]. Such figures do not belong on one scale. **[O]**

**The measures have since come apart.** Version 1.0 of this guide said controllability, evaluation awareness, and no-CoT capability would all move the same way whatever their cause. Later releases show that they need not (Figure 3). GPT-6.2 Astra does more serial work per output token than GPT-6 Astra, yet controls its written reasoning less well [86]. GPT-6.3 Astra's controllability fell on question answering (25.1% against 32.4% for GPT-6.2 Astra) and rose on hard mathematics (31.1% against 16.0%); part of the first figure is explicit refusal, and excluding refusals it is 41.3% [87]. **[O]** So controllability is not a stand-in for in-pass capability, and it moves with post-training. **[E]**

| Model | Serial steps without reasoning (Epoch AI) | CoT controllability (OpenAI) |
|---|---|---|
| GPT-6.1 Sol | 8.3 | 44.8% |
| GPT-6 Astra | 10.5 | 60.9% |
| GPT-6.2 Astra | 12.3 | 38.6% |

**Figure 3.** Two monitorability measures that rose together in September diverged in November. Middle column: serial steps solved in a single output token at 25% above chance, on a benchmark Epoch AI calls not yet final. Right column: compliance with instructions about the chain of thought, at 750 to 1,250 tokens. Sources: [50][68][86].

**Outside measurements agree on the capability, not the cause.** Nanda's index put GPT-6 Astra at about 7.2 arithmetic steps without reasoning, against 4.1 for the strongest other model tested, far ahead on synthetic multi-step tasks but "merely very good" on obscure recall. He judges looping "highly likely" but "unproven" [70]. MBaert finds that Astra's success tracks how many speculative iterations a task needs rather than its nominal step count [76]. Arike reports that GPT-6.1 Sol closes 80% (95% interval 72 to 87%) of the gap between GPT-6 Sol and Astra, and argues that it is probably looped too [71]. On the same index UK AISI measured GPT-6.2 Astra at 171 against 159 for GPT-6 Astra [86], and Anthropic reports 131 for Claude Opus 5.6 [95]. Ten points double the odds of solving a problem. **[O]** The forum results are author-run and not peer-reviewed.

**Capability can rise without a declared loop.** Google DeepMind's Gemini 4 Argon closed 80% of the index gap between Gemini 3.1 Pro and GPT-6 Astra. Google ties such gains to pre-training quality, and its report describes no loop that we found [88]. **[O]** Raschka credits Astra mainly to "improved training recipes and training data", with looping that "might help a bit" [53]; Arike guesses "three to four loops" [54]. Both are opinions.

**What follows.** **[E]** A jump in no-CoT capability is what looping would produce and also what better pre-training would produce. The two differ in what comes next. Training gains reach every developer on roughly the same schedule, while a loop count is a setting that one developer can raise, within limits ([Section 3.7](#37-the-counter-case)). Only evidence about how the model computes separates them: disclosure, or the measurements in Part II.

### 3.7 The Counter-Case

Looping has real benefits, and part of the risk case is speculative. It delivers the same reasoning with fewer parameters: Thinking Machines estimates that a non-looped model would need more than 1.5 times the training compute to match Inkling 2 Mini's loss [78]. Ouro's authors report that its reasoning traces align more closely with its answers than explicit chain of thought does, and that harmful responses fall as steps increase [5]; neither result has been independently replicated. **[O]** Hidden computation per token stays bounded, and no unbounded state passes between tokens as in a classic recurrent network. **[E]**

Nor can the count simply be turned up. The 2.6B Ouro Thinking model falls from 76.44 at four steps to 39.26 at eight on OlympiadBench [5]. The varloop model tolerates ten passes, but most of its gains stop at three [78]. **[O]** The developers that disclose loops have also published the best measurements of their effect. A policy that penalizes looping as such would punish that openness. **[E]**

---

## 4. What Theory Says About Serial Depth

Fixed-depth transformers cannot solve some sequential problems in one pass; chain of thought or looping lifts the limit. Those problems are the basis of the probes in [Section 5.4](#54-black-box-serial-depth-behavior).

Fixed depth is limited. Self-attention cannot model periodic languages such as parity, or hierarchical structure, unless layers or heads grow with input length [26], and transformers fail at state tracking, such as composing permutations, over long sequences [25]. Writing steps out helps in proportion to their number [23]. So does depth: transformers whose depth grows with the logarithm of input length solve graph connectivity, which fixed-depth ones cannot under standard conjectures [24]. **[O]**

Loops can stand in for tokens. A *k*-layer transformer looped *L* times nearly matches a *kL*-layer model on addition, *p*-hop induction, and math; *T* loops can simulate *T* steps of chain of thought; and looping helps reasoning far more than memorization [19]. Looped transformers can emulate programmable computers [20], learn learning algorithms with under 10% of the parameters [21], and generalize to longer inputs when the step count adapts [22]. Fixed-depth models are not helpless, though: they already do some latent multi-hop reasoning, with strength that varies by relation [49]. **[O]**

This suggests asking problems of controlled serial depth in a format that forbids writing steps out. A fixed-depth model's accuracy should fall once depth exceeds what one pass can do, while a looped model's holds for longer. A larger fixed-depth model also holds for longer, which is why [Section 6](#6-combining-signals-into-a-verdict) never lets behavior decide alone. **[E]**

---

**Part II: Detection.** *Methods by access level, their confounders, and how to combine them into a verdict*

## 5. Detection Methods by Access Level

White-box methods observe looping; gray- and black-box methods infer it. Table 6 gives the signal each method yields and how far a result can move a verdict. Only white-box inspection that finds looping can decide alone.

**Table 6.** Detection methods, by the access they need.

| Method | If found | If absent | Main confounders |
|---|---|---|---|
| **White box: config, code, weights, activations** |  |  |  |
| Config and modeling code | Decisive | Weak | Custom code that loops without declaring it |
| Shared or missing layers in the weights | Strong | Very weak | Looped blocks are stored once; pruning and merges also leave gaps |
| Convergence across iterations | Moderate | Weak | Carry loops may not settle; normalization effects |
| Settling of decoded predictions | Moderate | Weak | Early-exit models settle too |
| **Gray box: log-probabilities** |  |  |  |
| Width; compute-to-capacity ratio | Context | Context | Every input is a rough estimate; mixture-of-experts pushes the other way |
| **Black box: ordinary API access** |  |  |  |
| Latency slope with serial depth | Weak to moderate | Very weak | Hidden reasoning, batching, speculative decoding, early exit |
| Compute-knob response without extra tokens | Moderate | Very weak | Hidden reasoning, routing to another model |
| No-CoT accuracy against serial depth | Weak | Weak | Model scale and training data |
| Model-family fingerprint [35][36] | Context | Context | Fine-tuning; a loop added to a known base model |

### 5.1 White Box: Open Weights

#### Config and code

Looped models must tell their modeling code how many iterations to run. Huginn declares `mean_recurrence` (32) and `n_layers_in_recurrent_block` (4); Ouro declares `total_ut_steps` (4) and `early_exit_threshold`; Nanbeige declares `num_loops` (2); ALBERT declares layer sharing through `num_hidden_groups`. **[O]** Field names are not standard. Inkling 2 Mini nests its settings in `text_config.loop_config` (`core_start`, `core_end`, `num_passes`), Dory uses `n_recurrent_loops`, and IQuest `loop_num`, so read the whole file rather than searching for a known key.

Absence is weak evidence, because custom code can loop without a config field. Such code is loaded through `auto_map` and needs `trust_remote_code`. Read the forward method: a loop over a shared module, or a module list that repeats one object, is decisive.

#### Parameter sharing in the weights

Weight files give three patterns, in decreasing order of directness.

1. **Duplicates or missing slots.** An export may clone a shared block once per use, leaving byte-identical layers. Hugging Face `save_pretrained` instead drops duplicate names, so a stack that repeats one module usually shows missing indices. Pruning also leaves gaps, so a gap is a reason to read the code, not a verdict.
2. **Low-rank relation.** Two layers may differ by a low-rank matrix, as in a shared base plus per-layer LoRA [7]. Independently trained layers do not: adjacent layers of SmolLM2-135M sit 1.32 to 1.41 apart in relative Frobenius distance, close to the square root of 2 expected of unrelated matrices of equal norm.
3. **Storage-level reuse.** A looped block is normally stored once, so the file shows a shallow model and no sharing at all. The analyzer cannot tell such a file from a fixed-depth model.

The scorer therefore treats weight sharing as one-sided: finding it is strong evidence, and not finding it is almost none. **[E]**

#### Representation similarity

Layer-by-layer similarity matrices (cosine or linear CKA [39]) show block structure in most models, and many deeper layers are redundant in fixed-depth ones [47][48]. A repeated block can add a periodic pattern, which the toolkit measures as excess similarity at one lag over its neighbors. On SmolLM2-135M the excess is 0.002, effectively none. Weight reuse does not guarantee repeated representations, so this is supporting evidence only. **[E]**

#### Iterate the core and watch it settle

The most informative activation test runs the suspected core repeatedly and records the state after each pass. A fixed-depth stack has no reason to converge (Figure 4). A looped one often does, but not always. In an inspection of eight looped models, 98 to 100% of tokens settled in the re-read loops (Huginn, Rec-OLMo, Parcae). Among carry loops only LoopUS and the larger Ouro settled; in the smaller Ouro the last steps were still about half as long as the first [82]. **[O]** Settling is good evidence of a loop, and its absence does not clear a carry loop. **[E]**

| Step | SmolLM2-135M, fixed depth, measured | Contracting core, synthetic (ratio 0.72 per pass) |
|---|---|---|
| 1 | 0.659 | 0.6 |
| 5 | 0.230 | 0.16 |
| 10 | 0.209 | 0.031 |
| 15 | 0.302 | 0.006 |
| 20 | 0.389 | 0.0012 |
| 25 | 0.159 | 0.00023 |
| 29 | 1.016 | 6.1e-05 |

**Figure 4.** A settling loop shrinks its changes at every pass; a fixed stack does not. The measured curve is the toolkit's run on SmolLM2-135M (48 tokens). The synthetic curve illustrates the geometric decay that Geiping et al. report for many Huginn tokens [4]. Values are the median relative state change at selected layers or passes; the PDF charts all 29.

The toolkit reports a tail contraction ratio of 1.12 for SmolLM2-135M, where values below 1 mean settling. That number is inflated by its last step, because the final hidden state that Hugging Face returns comes after the output normalization; without that step the ratio is about 1.04. Neither value suggests settling, but near the threshold the choice would matter. The ratio is also a geometric mean of successive changes, so it depends only on the first and last change in the tail; look at the whole curve before trusting it. **[E]**

Decoding each pass with the logit lens [37] gives a settling step per token, the pass after which the predicted distribution stops changing. Huginn uses this quantity as its exit rule [4]. Repeating one layer of a fixed-depth model is not a useful control: such models tolerate deleting and swapping middle layers [47][48], so surviving repetition shows robustness, not recurrent training.

### 5.2 Gray Box: Log-Probabilities

The final layer maps a *d*-dimensional state to the vocabulary, so logit vectors from many prompts span at most *d* dimensions. Carlini et al. used this to confirm hidden sizes of 1024 and 2048 for two OpenAI models [30]; Finlayson et al. estimated about 4096 for gpt-3.5-turbo and showed that the same measurement can detect model updates [31]. **[O]** Width alone says nothing about looping.

It becomes useful in a ratio of compute per token (from decode latency on known hardware, or a published figure) to stored capacity (from width, a published size, or memorization probes). Looping raises the ratio and mixture-of-experts lowers it. Ouro's authors report that looped and non-looped models store knowledge similarly [5], and recall in the varloop model did not move with pass count [78], so recall is a usable proxy for capacity. **[S]** Every input has wide error bars, so the scorer caps this signal at 2. In the toolkit both gray-box estimates are Python functions without a command of their own.

### 5.3 Black Box: Timing

**The hypothesis is narrow.** If a model runs more iterations on items that need more serial steps, time to first token should rise with serial depth even when prompt and output length are identical. A fixed-depth dense model should show no such slope. Neither should a loop with a fixed count, which describes most released looped models, including the only declared commercial flagship. And open looped models that could adapt mostly do not spend visibly more iterations on harder problems [82]. **[E]** The premise may still hold for some production systems: Z.ai says it is working on giving harder tokens more iterations [80].

| Serial depth | Fixed depth, any knob setting (s) | Adaptive looped, knob low (s) | Adaptive looped, knob high (s) |
|---|---|---|---|
| 1 | 0.3108 | 0.3321 | 0.4264 |
| 2 | 0.3088 | 0.3460 | 0.4363 |
| 4 | 0.3096 | 0.3669 | 0.4672 |
| 8 | 0.3092 | 0.4125 | 0.5156 |
| 12 | 0.3092 | 0.4671 | 0.5571 |

**Figure 5.** What a slope would look like if the hypothesis held. Output of the toolkit's simulator, not a real endpoint (seed 0; 72 requests per looped point, 216 per fixed point; half the interquartile range is about 0.012 to 0.017 s; values are median TTFT). A looped model with a fixed count would trace a flat line like the fixed-depth column.

**Design controls.** The toolkit's task generators keep prompt length identical across depths within each family and cap the output at a few tokens. All conditions are shuffled into one seeded order, so drift in server load spreads across depths. The analysis regresses log latency on depth, with request order as a covariate for remaining drift and prompt tokens as another when they vary. It drops the slowest 5% of requests per family, measured against each depth's own median so that slow deep items are not trimmed for being deep, and pools families by inverse variance into a z-score. Requests whose usage reports hidden reasoning tokens are excluded from the timing and knob signals. The accuracy curves do not exclude them, so check usage fields before reading an accuracy curve as no-CoT performance.

Where a provider does not report hidden tokens, the toolkit expresses the TTFT increase across the depth range in units of the median inter-token latency. An extra loop on the first token costs a fraction of one decode step, so an increase worth tens of tokens points to hidden decoding or routing. **[E]**

**Table 7.** Timing confounders and what to do about them.

| Confounder | Effect | Mitigation |
|---|---|---|
| Batching and queueing | Large, variable delays unrelated to the request | Interleave and repeat; use medians; difference consecutive tokens to cancel shared delay [32] |
| Speculative decoding, multi-token prediction | ITL depends on draft agreement and has its own signature [32] | Use TTFT; keep outputs to one or two tokens |
| Unreported hidden reasoning | TTFT rises with difficulty as unseen tokens are decoded | Check usage; express the effect in inter-token latencies |
| Rate limiting, gateway buffering | Server-side pacing; bursts of tokens | Stay well below the limit; if chunks arrive in bursts, use TTFT only |
| Quantization or hardware change | Step change in latency | Interleave; fingerprint [35]; repeat on another day |
| Early exit, Mixture-of-Depths | Content-dependent compute without loops | Not separable by timing; combine with other families |
| Prefix caching | Repeated prefixes run faster [33] | Randomize content so prompts share no long prefix |
| Routing to another model | Latency changes with the route | Fingerprint responses [35]; check consistency |
| Network jitter, new connections | Noise; each TLS handshake adds round trips to TTFT | Same client and network throughout; repeat |

**Plan for a small effect.** Suppose log TTFT varies with a standard deviation of 0.2 between identical requests and the true increase across the depth range is 10%. Detecting it at z = 3 takes about 80 requests at each of the shallowest and deepest depths, per task family (Figure 6). The toolkit's example plan sends 6 per depth. A null from a plan that size says almost nothing, and a positive one needs replication. **[E]**

| True TTFT increase | Latency noise 0.1 (log s.d.) | Noise 0.2 | Noise 0.4 |
|---|---|---|---|
| 5% | 76 | 303 | 1,210 |
| 10% | 20 | 80 | 318 |
| 20% | 6 | 22 | 87 |
| 30% | 3 | 11 | 42 |

**Figure 6.** Most plausible effects need far more requests than a casual probe sends. Requests per task family at each extreme depth for a two-sample test at z = 3, with independent log-normal noise. Take the noise level from your own reference runs.

**How to read the result.** A large pooled slope that survives every control and replicates is weak to moderate evidence of content-dependent compute, of which adaptive looping is one source. A null is close to no evidence. Adaptive depth is also hard to serve, because "tokens with different numbers of loops cannot share a uniform forward pass"; continuous depth batching recovers up to 99% of the estimated available speedup on Ouro [42], but whether production servers use it is unknown. Self-speculation built for looped models [72][73] would put a convergence-dependent pattern into inter-token latency, which is untested as either confounder or signature. **[E]**

Timing does leak architecture in other respects. Majidi et al. detect speculative decoding remotely and rank candidate layer counts, hidden sizes, and head counts from a model of GPU timing [32]. Their model assumes a fixed layer count and does not cover looped or mixture-of-experts models. **[O]**

### 5.4 Black Box: Serial-Depth Behavior

The toolkit asks four kinds of question in which depth varies while prompt length stays fixed, and accepts only a final answer.

**Table 8.** Serial-depth task families.

| Task | Depth parameter | Why it probes serial computation |
|---|---|---|
| Pointer chasing | Hops along a random 26-letter cycle | Composition of *k* lookups. Beyond 13 hops the backward route is shorter, so keep depth at 13 or below |
| Permutation tracking | Real swaps among 24 operations on 5 items | Word problem over S5, the standard state-tracking task [25] |
| Prefix parity | Length of the prefix whose parity is asked | Out of reach of fixed-depth attention in general [26] |
| Graph reachability | Shortest-path length | Connectivity needs depth that grows with path length [24] |

The signals are chance-corrected accuracy at each depth and a retention ratio, the deepest third over the shallowest third. They measure single-pass serial capability, which bounds how much reasoning can escape the chain of thought whatever the architecture. Think Fast [92], Nanda's index [70], and UK AISI's time horizon [50] measure the same capability at larger scale. As an architecture test they are weak, because scale and training raise the curve too. **[E]**

Two cautions apply to the depth axis. It is a nominal step count: all four problems have parallel solutions in about log2(d) stages, the mechanism behind [24], and Astra's results show that apparently serial tasks can have further shortcuts [76]. And the default grid of 1, 2, 4, 8, and 12 may be too coarse for small models. In Figure 2 a 26B-scale model was near chance by six hops at five passes, so a grid of 1 to 6 would separate loop counts that the default grid would mostly miss. **[E]**

Two contrasts make behavior more diagnostic. *Depth extrapolation*: where a budget control exists, the shape of accuracy against it is informative, since Ouro degrades past its trained count [5] while Huginn [4] and the varloop model [78] level off. *Manipulation against storage*: a model whose serial accuracy is high relative to its factual recall is more likely to be reusing computation [5][19]. The varloop sweep supports this contrast within one model [78]. **[O]** Astra shows the same profile [70], but no one has tested it as a classifier across models, where differences in training data also move recall. **[S]**

### 5.5 Black Box: Compute Knobs

Some APIs expose an effort or budget setting. If raising it increases latency and accuracy while visible and billed output tokens stay the same, extra computation is happening inside the pass or before the first token. The usual explanation is hidden reasoning tokens, and the toolkit excludes any request whose usage reports them. What remains is moderate evidence of in-pass compute scaling. **[E]** Dory shows that the idea is practical: its serving stack sets one to four loops through one configuration value, and its reported SWE-bench Verified score runs 50.3, 59.5, and 61.8 at one, two, and four loops [66]. **[O]**

---

## 6. Combining Signals into a Verdict

The scorer treats each signal as a likelihood ratio between "recurrent" and "fixed", caps it, discounts signals that share confounders, adds a prior, and decides only when independent families agree.

### 6.1 Likelihood Ratios and Families

For a signal *s* with value *x*, reference models supply densities under each class, and the contribution is

$$
\mathrm{LLR}(x) = \log \frac{p(x \mid R)}{p(x \mid F)}
$$

clipped to a cap so that no single measurement dominates. The cap is 3 for most signals (about log 20), 5 for weight signals, 2 for the compute-to-capacity ratio, and 1.5 for behavioral and knob-accuracy signals. Two constraints keep Gaussian likelihoods honest. When the classes have different spreads the raw ratio turns around in the tail, so that a strongly negative slope would count as evidence for looping; each signal therefore has a direction, and values past the turning point are scored as if they sat on it. Signals that can confirm looping but not rule it out, such as weight sharing, have a floor of -0.5.

Signals in one family share confounders, so adding them would double count. For *n* signals with mean contribution *m*, the family contributes

$$
\Lambda_f = m \, \frac{n}{1 + (n-1)\rho}, \qquad \rho = 0.5
$$

clipped again (config 7, weights 5, dynamics 3, timing 3, and 2 each for gray box, behavioral, and knob). Posterior log-odds are prior log-odds plus the sum over families. This is a heuristic. The exact combination would use the signals' covariance, estimated from reference models once there are enough of them, and independence between families is only approximate: knob latency shares server load and hidden tokens with timing. **[E]**

### 6.2 Decision Rule and Priors

**Table 9.** Decision rule at the default settings.

| Verdict | Condition |
|---|---|
| Recurrent | Posterior at least 0.9, supported either by two or more families with a contribution of at least 0.5 each, or by a white-box config or weights family with at least 3 |
| Fixed | Posterior at most 0.1, with the same agreement condition in the other direction |
| Inconclusive | Anything else |

Config evidence is asymmetric. A declared loop contributes +6, a standard fixed-depth class -1.5, and unrecognized custom code 0, so absence never decides alone. Set the prior from public statements, papers, model cards, and family fingerprints, and report the verdict at several priors. A verdict that flips between 0.2 and 0.8 is driven by the prior.

### 6.3 Worked Example (Synthetic)

The simulator plays one fixed-depth and one adaptive looped endpoint, and the config is treated as unrecognized custom code. Table 10 shows the result with likelihoods fitted to a simulated reference fleet and with the built-in defaults.

**Table 10.** Family contributions and verdicts for two simulated endpoints, at a prior of 0.5.

| Endpoint, likelihoods | Timing | Knob | Behavioral | Posterior | Verdict |
|---|---|---|---|---|---|
| Looped, fitted | +3.0 | +2.0 | -0.06 | 0.993 | Recurrent |
| Looped, defaults | +3.0 | +0.75 | -1.42 | 0.912 | Recurrent, barely |
| Fixed, fitted | -3.0 | -1.98 | -0.03 | 0.007 | Fixed |
| Fixed, defaults | -2.03 | -2.0 | -1.35 | 0.005 | Fixed |
| Either, fitted, strict independence | as above, latency counted once |  |  | 0.993 or 0.007 | Inconclusive |

Both fitted decisions rest on timing and the knob, two latency families that share confounders. With `--strict-independence`, which counts them once, both endpoints are inconclusive. Use that flag on any real endpoint, and treat a verdict supported only by latency as one line of evidence rather than two. The evidence in [Section 5.3](#53-black-box-timing) strengthens that advice, because the simulator assumes the difficulty-dependent halting that open looped models mostly lack. **[E]**

---

**Part III: Validation and Practice.** *Benchmarking on known models, the toolkit, limits on use, and recommendations*

## 7. Validation on Known Models

Before measuring an undisclosed model, measure documented ones with the same plan and serving setup, and report how often the classifier decides and how often it is wrong.

### 7.1 Reference Sets

**Table 11.** Reference models for a first real benchmark, in order of value.

| Group | Candidates |
|---|---|
| Same weights, adjustable loop count | TML-d24-varloop-research (1 to 5 passes, usable to 10) [79]; Dory (1 to 4) [66]; Huginn-0125 [4]; Ouro at a set step count [5] |
| Fixed loop count | Nanbeige4.2-3B [59]; Inkling 2 Mini [78]; IQuest-Coder-V1 Loop [89] |
| Adaptive exit enabled | Huginn with its KL exit [4]; Ouro with its gate [5]; Mixture-of-Recursions checkpoints, where released [6] |
| Retrofitted loops with their base models | Released retrofitting checkpoints [8]; LoopUS [91] |
| Fixed depth, similar size | Qwen2.5 0.5B to 3B, SmolLM2, OLMo-2, Llama 3.2 |
| Confounder controls | A mixture-of-experts model (Qwen1.5-MoE-A2.7B); an early-exit model (LayerSkip [16]); a server running speculative decoding |

The first group has grown since version 1.0, and it should set the design. Comparing different models confounds looping with size, data, and training. Comparing one model with itself at different loop counts removes all three, so it should come first: a signal that cannot separate one pass from three in the same weights will not identify an unknown model. **[E]**

GLM-5.4 is a tempting commercial reference, because its loop is declared and its predecessor GLM-5.3 is not described as looped. It is an imperfect one. The two differ in training as well as looping, and GLM-5.4's API offers no setting without thinking [80], so no-CoT probes and hidden-token exclusion do not apply cleanly. **[E]**

### 7.2 Protocol

1. Run the identical probe plan against every reference and the target, on the same inference server, hardware, batching, and sampling settings where you control them. A different serving stack can shift timing by more than the architecture does.
2. Label references from their documentation only.
3. Start with within-model loop sweeps. Drop any signal that does not respond to loop count.
4. Leave each reference out in turn, fit likelihoods to the rest, and score it. Hold out every loop setting of a model together, or the classifier will be tested on weights it has seen; `validate` leaves out one reference at a time, so group them yourself.
5. Report coverage (the share decided), wrong decisions, Brier score, and log loss.
6. Repeat at a second load level and on a second day. Treat an effect that does not replicate as noise.
7. Only then score the target, with fitted likelihoods and several priors.

### 7.3 Results So Far

**Table 12.** What has been checked, and what the checks found.

| Check | Data | Result |
|---|---|---|
| Config inspection, original set | 8 published configs | All correct. Huginn-0125, Ouro-1.4B, Ouro-2.6B-Thinking, and ALBERT-base-v2 recurrent or weight-shared; Qwen2.5-0.5B, SmolLM2-135M, OLMo-2-1B, and Qwen1.5-MoE-A2.7B standard |
| Config inspection, later releases | 5 looped configs | Nanbeige4.2-3B, Dory, and IQuest Loop flagged as looped, with wrong applied depth for the last two. Inkling 2 Mini and the varloop model returned "unknown": the tool misses their nested loop settings |
| Weight sharing, fixed model | SmolLM2-135M | 30 distinct layers, no exact or low-rank pairs, adjacent distance 1.32 to 1.41 |
| Weight sharing, looped model | None | Not yet run |
| Dynamics, fixed model | SmolLM2-135M, 48 tokens | Tail contraction 1.12 (about 1.04 without the normalized last step), periodicity excess 0.002 |
| Scoring, synthetic fleet | 6 fixed and 6 looped simulated endpoints | Leave-one-out coverage 0.58 with no wrong decisions, Brier 0.016. Of 5 undecided, 4 were looped. With strict independence, coverage is 0 |
| Black-box probes, real endpoints | None | Not yet run |

> [!WARNING]
> **The black-box classifier has no measured error rate.** The synthetic fleet tests the pipeline, not the world. The probes have not been run against a real endpoint, and no weights or per-iteration activations from a real looped model have been analyzed with the toolkit. Until the first group in Table 11 has been measured, a decided black-box verdict from this toolkit should not be published.

### 7.4 Adversarial Robustness

A provider that does not want its architecture inferred can pad latency to a constant per token or release tokens at fixed intervals; Majidi et al. discuss both defenses and their latency cost [32]. Either removes the timing family and leaves only the weaker behavioral and knob signals. Outside detection complements disclosure and cannot replace it. **[E]**

---

## 8. The Toolkit

The companion package `packages/recurrent_depth` implements the measurements and scoring above. It depends only on numpy, plus torch and transformers for `capture-hidden`, runs in the repository's `python-ci` container, and never downloads a model. Every command prints or writes JSON that `score` can combine.

**Table 13.** Toolkit commands.

| Command | Section | What it does |
|---|---|---|
| `inspect-config` | [5.1](#51-white-box-open-weights) | Classifies a `config.json`; reports declared loops, exit settings, mixture-of-experts fields, and stored against applied depth. Confirm the depth by hand |
| `inspect-weights` | [5.1](#51-white-box-open-weights) | Memory-maps safetensors, finds exact and low-rank layer sharing and missing indices, and compares declared with stored depth |
| `capture-hidden` | [5.1](#51-white-box-open-weights) | Records per-layer states and the unembedding from a local checkpoint (first 256 tokens by default). Per-iteration states may need hooks in the model's own code |
| `analyze-hidden` | [5.1](#51-white-box-open-weights) | Contraction, similarity periodicity, and logit-lens settling steps (KL threshold 5x10^-4) |
| `probe` | [5.3](#53-black-box-timing) | Runs a seeded, interleaved plan against an OpenAI-compatible endpoint under a hard request budget (default 500, retries included), rate limit, and terms acknowledgement. Refuses redirects, so a key is never forwarded |
| `features` | [5.3](#53-black-box-timing), [5.4](#54-black-box-serial-depth-behavior) | Computes timing slopes, retention, and knob effects from probe records |
| `score` | [6](#6-combining-signals-into-a-verdict) | Combines signal files into a verdict with family contributions and notes. Defaults: prior 0.5, threshold 0.9, two families |
| `fit`, `validate` | [7](#7-validation-on-known-models) | Fits likelihoods to labeled references; runs the leave-one-out benchmark |
| `simulate`, `simulate-fleet` | [6.3](#63-worked-example-synthetic) | Synthetic endpoints for offline testing |

**A first run.** Step 3 below reproduces the synthetic-fleet row of Table 12, and step 4 the first row of Table 10. For a real endpoint, replace `simulate` with `probe plan.json --out records.jsonl` after setting `acknowledge_terms` truthfully, and measure the references with the same plan first.

```bash
rd() { docker compose --profile ci run --rm -T \
         -e PYTHONPATH=packages/recurrent_depth/src python-ci \
         python -m recurrent_depth "$@"; }

# 1. White box: a local checkpoint in $M (nothing is downloaded)
rd inspect-config  $M/config.json             > config.json
rd inspect-weights $M --config $M/config.json > weights.json
rd capture-hidden  $M --text "..." --out states.npy --unembed-out unembed.npy
rd analyze-hidden  states.npy --unembed unembed.npy > dynamics.json

# 2. Black box: a simulated adaptive looped endpoint
rd simulate --kind recurrent --knob --out rec.jsonl
rd features rec.jsonl --knob-order low,medium,high > rec_signals.json

# 3. Calibrate and validate on labeled references
rd simulate-fleet --n-each 6 --out refs.json
rd validate refs.json
rd fit refs.json --out models.json

# 4. Score (config unknown, as for custom code)
echo '{"signals": {"config_recurrence": 0.5}}' > custom_code.json
rd score rec_signals.json custom_code.json --models models.json
```

On SmolLM2-135M, scoring `config.json` and `weights.json` from step 1 returns "inconclusive" at a posterior of 0.10, as intended: a standard config and unshared weights are both absences.

**Treat inputs as untrusted.** A probe plan decides where requests go and which environment variable is sent as a key. The harness accepts only `*_API_KEY` names from a plan file and prints the destination before the first request, but read any plan you did not write. The weight reader refuses index files that point outside the checkpoint directory. `--trust-remote-code` runs the checkpoint's own Python, so use it only on code you have read.

---

## 9. Guardrails and Responsible Disclosure

- **Stay inside terms and law.** Query only endpoints you are authorized to use, within their terms and rate limits. Take legal advice where terms are unclear; this guide is not legal advice.
- **Do not extract.** Do not attempt to recover weights, embedding matrices, or training data. Limit width estimation to vectors you are entitled to collect, at normal rate limits, and report a single number.
- **Do not bypass access controls.** Do not evade rate limits with multiple accounts, spoof clients, or probe infrastructure other than the public API.
- **Do not touch other users.** Some published timing attacks infer other customers' prompts or traffic [33][34]. They are cited here as confounders, not methods.
- **Disclose to the provider first.** Share findings that reveal an undisclosed design before publishing and allow time to respond, as Majidi et al. did months ahead of publication [32].
- **Publish the uncertainty with the verdict.** Give evidence, priors, coverage, and error rates, and never present a reported architecture as fact.

---

## 10. Recommendations

### 10.1 For Evaluators

Measure no-CoT accuracy against controlled depth on every frontier model, whatever its architecture, and report it separately from controllability, because the two can move in opposite directions ([Section 3.6](#36-case-study-astra-and-what-followed)). Ask developers for architecture details under your access agreement before inferring them. When you do infer, publish the method, the reference benchmark, and the inconclusive rate. **[E]**

### 10.2 For Developers

Four disclosures would make most outside detection unnecessary. **[E]**

1. State loop counts, whether they are adaptive, and their range at inference, in the model or system card. Thinking Machines and Z.ai already state theirs [78][80].
2. Report monitorability and no-CoT capability at more than one loop count, as the varloop release does, and train with reinforcement learning at each count tested. Without that comparison readers cannot separate an architectural cause from a capability one.
3. Offer decoded intermediate states to monitors and auditors, with one lens per iteration where the design needs it [83].
4. Count training and inference compute directly rather than from parameter counts.

### 10.3 For Policy Bodies

Ask for maximum serial depth per token (layers applied, including loops) alongside parameter count for models above existing compute thresholds. The EU General-Purpose AI Code of Practice comes close: signatories give the AI Office "a high-level description of the model's architecture" in a non-public Model Report [77], which need not state loop counts. UK AISI now asks developers to weigh the effect of architecture choices on monitorability [93]. We found no enacted instrument that asks for loop counts. Do not estimate compute from parameter counts for models that may reuse parameters, and treat outside architecture inference as a reason to ask questions, not as a finding, unless it is benchmarked and decisive. **[E]**

### 10.4 For Deployers

An organization that runs frontier models with tools inherits the developer's ability to verify alignment. A written policy is better than case-by-case vendor decisions. One workable pattern has three parts. **[E]**

1. **A criterion keyed to reported monitorability and architecture, not to a vendor.** Keep out of sensitive environments any model whose developer reports that monitoring its reasoning is unreliable, or documents heavy reliance on looping without monitorability results. This depends on disclosures that may be absent and may exclude the most capable model.
2. **An evaluation-only exception.** Excluded models may run in isolation, with no organizational data, credentials, or network reach beyond the harness, under named approval and full logging. Isolation costs effort but produces the comparative evidence the policy needs.
3. **Revisit triggers with an owner and a date.** Reconsider when the developer publishes loop counts with monitorability metrics, when third-party sabotage evaluations reach parity with conventional models, when verification that does not rely on readable reasoning is externally validated, or when looping becomes universal and exclusion stops being an option.

Version 1.0 keyed the first criterion to looping itself. The evidence in [Section 3.3](#33-does-looping-reduce-monitorability) does not support treating every looped model as less monitorable, so reported monitorability now comes first. Either criterion penalizes developers who measure and report most; a policy should count a developer's disclosure practice in its favor.

Some controls keep their value whatever the architecture, because none depends on reading the model's reasoning: policy checks on outputs and tool calls before execution, least-privilege permissions per task without ambient credentials, sandboxing with egress control, sabotage and impossible-task evaluations on the organization's own workloads, an abstraction layer that makes switching providers a configuration change, and tool-call logs kept independently of the vendor.

### 10.5 Open Research Problems

- Run the within-model loop sweep of [Section 7](#7-validation-on-known-models) through the full black-box pipeline, and test the manipulation-against-storage contrast as a classifier across models.
- Measure monitorability in models trained with reinforcement learning at several loop counts, at larger scale.
- Establish whether any production system allocates iterations by difficulty, which timing probes assume.
- Extend per-token timing models [32] to looped and mixture-of-experts architectures, and publish latency jitter from real serving stacks so that studies can be sized.
- Test whether decoded loop states are faithful enough to monitor, and whether looped models vary hidden effort on inputs that look like evaluations.
- Design probe tasks with a provable minimum serial depth, so that the depth axis means what it says.

---

## 11. Checklists

**Before probing an endpoint**

- [ ] Use of the endpoint is authorized, and the plan fits its terms and rate limits
- [ ] Budget and rate limit are set, and `acknowledge_terms` is truthful
- [ ] Requests per depth come from measured jitter and a stated effect size (Figure 6)
- [ ] The classifier has been benchmarked leave-one-out on references served the same way
- [ ] Priors are written down before any target result is seen

**For each measurement run**

- [ ] Prompt length is constant across depths within each family; output is capped; temperature is 0
- [ ] Conditions are interleaved in a seeded random order
- [ ] Usage fields have been checked for hidden reasoning tokens, for accuracy curves as well as timing
- [ ] The run is repeated at a second load level and on another day

**Before publishing a verdict**

- [ ] Posterior, family contributions, and priors are reported, with strict independence applied
- [ ] Coverage and errors from validation are reported
- [ ] Confounders that could not be excluded are listed
- [ ] The provider has been informed and given time to respond
- [ ] Reported or rumored architecture claims are labeled as such

---

## 12. References

Web pages were retrieved between October and 22 December 2026. All arXiv identifiers, titles, and authors were rechecked against arXiv metadata for this version.

1. M. Dehghani et al., *Universal Transformers*, arXiv:1807.03819, ICLR 2019. https://arxiv.org/abs/1807.03819
2. A. Graves, *Adaptive Computation Time for Recurrent Neural Networks*, arXiv:1603.08983, 2016. https://arxiv.org/abs/1603.08983
3. A. Banino, J. Balaguer, and C. Blundell, *PonderNet: Learning to Ponder*, arXiv:2107.05407, 2021. https://arxiv.org/abs/2107.05407
4. J. Geiping et al., *Scaling up Test-Time Compute with Latent Reasoning: A Recurrent Depth Approach*, arXiv:2502.05171, 2025; weights released as `tomg-group-umd/huginn-0125`. https://arxiv.org/abs/2502.05171
5. R.-J. Zhu et al., *Scaling Latent Reasoning via Looped Language Models* (Ouro), arXiv:2510.25741, October 2025 (revised October 2026). https://arxiv.org/abs/2510.25741
6. S. Bae et al., *Mixture-of-Recursions: Learning Dynamic Recursive Depths for Adaptive Token-Level Computation*, arXiv:2507.10524, 2025. https://arxiv.org/abs/2507.10524
7. S. Bae et al., *Relaxed Recursive Transformers: Effective Parameter Sharing with Layer-wise LoRA*, arXiv:2410.20672, ICLR 2025. https://arxiv.org/abs/2410.20672
8. S. McLeish et al., *Teaching Pretrained Language Models to Think Deeper with Retrofitted Recurrence*, arXiv:2511.07384, 2025. https://arxiv.org/abs/2511.07384
9. M. Shapiro, *Retrofitting Recurrent Depth into a Pretrained Language Model: Installation, Extrapolation, Transfer, and Retention at Two Parameter Budgets*, arXiv:2608.11233, 2026. https://arxiv.org/abs/2608.11233
10. S. Hao et al., *Training Large Language Models to Reason in a Continuous Latent Space* (Coconut), arXiv:2412.06769, COLM 2025. https://arxiv.org/abs/2412.06769
11. S. Goyal et al., *Think before you speak: Training Language Models With Pause Tokens*, arXiv:2310.02226, ICLR 2024. https://arxiv.org/abs/2310.02226
12. J. Pfau, W. Merrill, and S. R. Bowman, *Let's Think Dot by Dot: Hidden Computation in Transformer Language Models*, arXiv:2404.15758, 2024. https://arxiv.org/abs/2404.15758
13. G. Wang et al., *Hierarchical Reasoning Model*, arXiv:2506.21734, 2025. https://arxiv.org/abs/2506.21734
14. A. Jolicoeur-Martineau, *Less is More: Recursive Reasoning with Tiny Networks*, arXiv:2510.04871, 2025. https://arxiv.org/abs/2510.04871
15. T. Schuster et al., *Confident Adaptive Language Modeling*, arXiv:2207.07061, NeurIPS 2022. https://arxiv.org/abs/2207.07061
16. M. Elhoushi et al., *LayerSkip: Enabling Early Exit Inference and Self-Speculative Decoding*, arXiv:2404.16710, ACL 2024. https://arxiv.org/abs/2404.16710
17. D. Raposo et al., *Mixture-of-Depths: Dynamically allocating compute in transformer-based language models*, arXiv:2404.02258, 2024. https://arxiv.org/abs/2404.02258
18. Y. Leviathan, M. Kalman, and Y. Matias, *Fast Inference from Transformers via Speculative Decoding*, arXiv:2211.17192, ICML 2023. https://arxiv.org/abs/2211.17192
19. N. Saunshi, N. Dikkala, Z. Li, S. Kumar, and S. J. Reddi, *Reasoning with Latent Thoughts: On the Power of Looped Transformers*, arXiv:2502.17416, ICLR 2025. https://arxiv.org/abs/2502.17416
20. A. Giannou, S. Rajput, J. Sohn, K. Lee, J. D. Lee, and D. Papailiopoulos, *Looped Transformers as Programmable Computers*, arXiv:2301.13196, 2023. https://arxiv.org/abs/2301.13196
21. L. Yang, K. Lee, R. Nowak, and D. Papailiopoulos, *Looped Transformers are Better at Learning Learning Algorithms*, arXiv:2311.12424, ICLR 2024. https://arxiv.org/abs/2311.12424
22. Y. Fan, Y. Du, K. Ramchandran, and K. Lee, *Looped Transformers for Length Generalization*, arXiv:2409.15647, ICLR 2025. https://arxiv.org/abs/2409.15647
23. W. Merrill and A. Sabharwal, *The Expressive Power of Transformers with Chain of Thought*, arXiv:2310.07923, ICLR 2024. https://arxiv.org/abs/2310.07923
24. W. Merrill and A. Sabharwal, *A Little Depth Goes a Long Way: The Expressive Power of Log-Depth Transformers*, arXiv:2503.03961, NeurIPS 2025. https://arxiv.org/abs/2503.03961
25. W. Merrill, J. Petty, and A. Sabharwal, *The Illusion of State in State-Space Models*, arXiv:2404.08819, ICML 2024. https://arxiv.org/abs/2404.08819
26. M. Hahn, *Theoretical Limitations of Self-Attention in Neural Sequence Models*, arXiv:1906.06755, TACL 2020. https://arxiv.org/abs/1906.06755
27. T. Korbak et al., *Chain of Thought Monitorability: A New and Fragile Opportunity for AI Safety*, arXiv:2507.11473, 2025. https://arxiv.org/abs/2507.11473
28. B. Baker et al., *Monitoring Reasoning Models for Misbehavior and the Risks of Promoting Obfuscation*, arXiv:2503.11926, 2025. https://arxiv.org/abs/2503.11926
29. S. Emmons et al., *When Chain of Thought is Necessary, Language Models Struggle to Evade Monitors*, arXiv:2507.05246, 2025. https://arxiv.org/abs/2507.05246
30. N. Carlini et al., *Stealing Part of a Production Language Model*, arXiv:2403.06634, ICML 2024. https://arxiv.org/abs/2403.06634
31. M. Finlayson, X. Ren, and S. Swayamdipta, *Logits of API-Protected LLMs Leak Proprietary Information*, arXiv:2403.09539, COLM 2024. https://arxiv.org/abs/2403.09539
32. S. Majidi, N. Mireshghallah, and K. Taram, *Leaky Language Models: Stealing Architecture and Inference Optimizations via Per-Token Timing*, arXiv:2607.20723, July 2026. https://arxiv.org/abs/2607.20723
33. N. Carlini and M. Nasr, *Remote Timing Attacks on Efficient Language Model Inference*, arXiv:2410.17175, 2024. https://arxiv.org/abs/2410.17175
34. T. Zhang, G. Saileshwar, and D. Lie, *Time Will Tell: Timing Side Channels via Output Token Count in Large Language Models*, arXiv:2412.15431, 2024. https://arxiv.org/abs/2412.15431
35. D. Pasquini, E. M. Kornaropoulos, and G. Ateniese, *LLMmap: Fingerprinting For Large Language Models*, arXiv:2407.15847, USENIX Security 2025. https://arxiv.org/abs/2407.15847
36. M. Sun et al., *Idiosyncrasies in Large Language Models*, arXiv:2502.12150, ICML 2025. https://arxiv.org/abs/2502.12150
37. nostalgebraist, *interpreting GPT: the logit lens*, LessWrong, 31 August 2020. https://www.lesswrong.com/posts/AcKRB8wDpdaN6v6ru/interpreting-gpt-the-logit-lens
38. N. Belrose et al., *Eliciting Latent Predictions from Transformers with the Tuned Lens*, arXiv:2303.08112, 2023. https://arxiv.org/abs/2303.08112
39. S. Kornblith, M. Norouzi, H. Lee, and G. Hinton, *Similarity of Neural Network Representations Revisited*, arXiv:1905.00414, ICML 2019. https://arxiv.org/abs/1905.00414
40. W. Lu, Y. Yang, K. Lee, Y. Li, and E. Liu, *Latent Chain-of-Thought? Decoding the Depth-Recurrent Transformer*, arXiv:2507.02199, 2025 (COLM 2025 workshop). https://arxiv.org/abs/2507.02199
41. S. Bai, J. Z. Kolter, and V. Koltun, *Deep Equilibrium Models*, arXiv:1909.01377, NeurIPS 2019. https://arxiv.org/abs/1909.01377
42. K. Schwethelm, D. Rueckert, and G. Kaissis, *Depth-adaptive Inference of Looped Language Models via Continuous Depth Batching*, arXiv:2608.09444, 2026. https://arxiv.org/abs/2608.09444
43. R. Lin, Y. Guo, R.-J. Zhu, H. Ye, and J. K. Eshraghian, *Allocating Recurrent Compute in Looped Language Models*, arXiv:2608.18230, 2026. https://arxiv.org/abs/2608.18230
44. A. Jeddi, M. Ciccone, and B. Taati, *LoopFormer: Elastic-Depth Looped Transformers for Latent Reasoning via Shortcut Modulation*, arXiv:2602.11451, ICLR 2026. https://arxiv.org/abs/2602.11451
45. Y. Wang et al., *RecurTrace: Adaptive Latent Reasoning with Loop-Time Memory*, arXiv:2609.03379, 2026. https://arxiv.org/abs/2609.03379
46. J. Fein-Ashley and P. Rashidinejad, *Solve the Loop: Attractor Models for Language and Reasoning*, arXiv:2605.12466, 2026. https://arxiv.org/abs/2605.12466
47. A. Gromov et al., *The Unreasonable Ineffectiveness of the Deeper Layers*, arXiv:2403.17887, ICLR 2025. https://arxiv.org/abs/2403.17887
48. V. Lad et al., *The Remarkable Robustness of LLMs: Stages of Inference?*, arXiv:2406.19384, 2024. https://arxiv.org/abs/2406.19384
49. S. Yang et al., *Do Large Language Models Latently Perform Multi-Hop Reasoning?*, arXiv:2402.16837, ACL 2024. https://arxiv.org/abs/2402.16837
50. OpenAI, *GPT-6 Astra System Card*, Deployment Safety Hub, September 2026. https://deploymentsafety.openai.com/gpt-6-astra
51. J. Kahn, *Safety experts warn novel design of OpenAI's Astra model could make future AI agents harder to monitor*, Fortune, 3 September 2026. https://fortune.com/2026/09/03/reports-openais-astra-model-uses-a-new-more-efficient-ai-architecture-alarms-ai-safety-experts-who-worry-the-method-makes-models-harder-to-control/
52. J. Pachocki, post on X, 2 September 2026. https://x.com/merettm/status/2095023204993490967
53. S. Raschka, *GPT-6 Astra, Looped Transformers, and Hidden Reasoning*, 9 September 2026. https://magazine.sebastianraschka.com/p/gpt-6-astra-looped-transformers-and
54. R. Arike, *How concerned should we be about Astra's recurrent architecture?*, LessWrong, 2 September 2026. https://www.lesswrong.com/posts/PLisnSFir8y5AHkmP/how-concerned-should-we-be-about-astra-s-recurrent
55. A. Efrati, *Exclusive: OpenAI Technique in 'Astra' Model Sparks Security Concerns*, The Information, 1 September 2026 (paywalled; not read directly for this guide; known through [51], [53], and [58]). https://www.theinformation.com/articles/secret-technique-behind-openais-astra-model-sparks-security-concerns
56. European Union, *Artificial Intelligence Act*, Article 51 (classification of general-purpose AI models with systemic risk). https://artificialintelligenceact.eu/article/51/
57. F. Gloeckle, B. Youbi Idrissi, B. Roziere, D. Lopez-Paz, and G. Synnaeve, *Better & Faster Large Language Models via Multi-token Prediction*, arXiv:2404.19737, ICML 2024. https://arxiv.org/abs/2404.19737
58. R. Brandom, *OpenAI's new reasoning technique alarms AI safety experts*, TechCrunch, 2 September 2026. https://techcrunch.com/2026/09/02/openais-new-reasoning-technique-alarms-ai-safety-experts/
59. Nanbeige LLM Lab, *Nanbeige4.2-3B* model card and config, Hugging Face, July 2026 (technical report arXiv:2607.22083). https://huggingface.co/Nanbeige/Nanbeige4.2-3B
60. J. Pachocki, *An Alien Mind*, OpenAI, 6 September 2026. https://openai.com/index/an-alien-mind/
61. AFP, *OpenAI shelves new AI model release over safety concerns*, via Cyprus Mail, 29 September 2026. https://cyprus-mail.com/2026/09/29/openai-shelves-new-ai-model-release-over-safety-concerns
62. TechCrunch, *OpenAI cuts ties with 3 safety researchers, WSJ reports*, 1 October 2026. https://techcrunch.com/2026/10/01/openai-cuts-ties-with-three-safety-researchers-wsj-reports/
63. K. Chan, *OpenAI fires 3 safety researchers in dispute over AI risks*, Associated Press, 9 October 2026 (via News4JAX). https://www.news4jax.com/business/2026/10/09/openai-fires-3-safety-researchers-in-dispute-over-ai-risks/
64. S. Palazzolo, A. Holmes, and A. Efrati, *OpenAI Scrambles to Fix Safety Issues Before Shipping Its Next Flagship Model*, The Information, 13 October 2026 (paywalled; not read directly; quoted from the Dealroom News summary). https://dealroom.co/news/info-5zetjt-openai-scrambles-to-fix-safety-issues-before-shipping-its-next-flagship/
65. Anthropic, *Claude Opus 5.5 System Card*, 22 September 2026, sections 6.6.1 and 6.6.4. https://www.anthropic.com/document/claude-opus-5-5-system-card
66. NVIDIA, *NVIDIA Nemotron Labs Dory 1.0 4B* model card, Hugging Face, 16 October 2026. https://huggingface.co/nvidia/NVIDIA-Nemotron-Labs-Dory1.0-4B-BF16
67. OpenAI, *GPT-4 Technical Report*, arXiv:2303.08774, 2023, Section 2. https://arxiv.org/abs/2303.08774
68. OpenAI, *Addendum to GPT-6 Astra System Card: GPT-6.1 Sol*, Deployment Safety Hub, 29 September 2026. https://deploymentsafety.openai.com/gpt-6-1-sol
69. T. Korbak, J. Wang, and M. Balesni, *OpenAI cannot make AI safe on its own*, open letter to OpenAI's Safety and Security Committee, Safety Advisory Group, and Mission Advisory Council, October 2026 (reported by TechCrunch, 8 October 2026). https://mikitabalesni.com/letter/letter.pdf
70. N. Nanda, *Astra can do a concerning amount with no chain of thought*, LessWrong, 10 September 2026. https://www.lesswrong.com/posts/eRmzz8J8Qkzqvzrgg/astra-can-do-a-concerning-amount-with-no-chain-of-thought
71. R. Arike, *GPT-6.1 Sol nearly matches the no-CoT performance of GPT-6 Astra*, LessWrong, 30 September 2026. https://www.lesswrong.com/posts/LqSZZAriGqgsGDQe3/gpt-6-1-sol-nearly-matches-the-no-cot-performance-of-gpt-6
72. H. Ha and J.-J. Kim, *WaveFront Decoding: Parallelized Self-Speculative Decoding for Looped Language Models*, arXiv:2609.23033, September 2026. https://arxiv.org/abs/2609.23033
73. Z. Liu et al., *LoopAhead: Speculating Ahead for Faster Decoding in Looped Language Models*, arXiv:2610.21594, October 2026. https://arxiv.org/abs/2610.21594
74. A. Marchenko et al., *Closing the Loop: Practical Training Recipes for Looped Language Models*, arXiv:2610.00673, September 2026 (revised December 2026). https://arxiv.org/abs/2610.00673
75. Z. Mu and Z. Wang, *Cross-Loop Query Handoff: How Later Loops Redirect Two-Hop Retrieval in the Ouro Looped Language Models*, arXiv:2610.34639, October 2026. https://arxiv.org/abs/2610.34639
76. MBaert, *Astra's no-CoT limits track speculative depth, not step count*, LessWrong, 11 September 2026. https://www.lesswrong.com/posts/WFc3NkuPaYFrYuaZd/astra-s-no-cot-limits-track-speculative-depth-not-step-count
77. *General-Purpose AI Code of Practice*, final version, July 2025, Safety and Security chapter, Measure 7.1 (Model Report). https://code-of-practice.ai/
78. Thinking Machines Lab, *Introducing Inkling 2 Mini*, 20 November 2026, with the model card at https://huggingface.co/thinkingmachines/Inkling-2-Mini. https://thinkingmachines.ai/news/inkling-2-mini/
79. Thinking Machines Lab, *TML-d24-varloop-research* model card and config, Hugging Face, November 2026. https://huggingface.co/thinkingmachines/TML-d24-varloop-research
80. Z.ai, *GLM-5.4*, developer documentation, undated, retrieved 22 December 2026. https://docs.z.ai/guides/llm/glm-5.4
81. H. Wang, I. B. Balappanawar, and H. Zhang, *On the Chain-of-Thought Monitorability of Looped Language Models*, arXiv:2610.02741, October 2026. https://arxiv.org/abs/2610.02741
82. P. Olszowiec et al., *Monitoring latent reasoning in looped language models*, arXiv:2610.18127, October 2026. https://arxiv.org/abs/2610.18127
83. W. Wang and F. Reid, *Looped Transformers under the Jacobian Lens: Does the Global Workspace Survive Recurrence?*, arXiv:2609.01924, 2026 (revised December 2026). https://arxiv.org/abs/2609.01924
84. A. C. Popescu, H. Sáez de Ocáriz Borde, and P. Liò, *Adaptive Depth in Looped Transformers: Diagnosing Learned Halting Gates and Trajectory Readouts*, arXiv:2607.20519, 2026 (revised December 2026). https://arxiv.org/abs/2607.20519
85. A. Lee, K. Krishnamurthy, J. Merullo, D. Balsam, and E. S. Lubana, *Interpreting Inkling 2 Mini*, Goodfire, 20 November 2026. https://www.goodfire.com/research/interpreting-inkling-2-mini/
86. OpenAI, *GPT-6.2 System Card*, Deployment Safety Hub, 17 November 2026. https://deploymentsafety.openai.com/gpt-6-2-astra-sol
87. OpenAI, *GPT-6.3 Astra System Card*, Deployment Safety Hub, 11 December 2026. https://deploymentsafety.openai.com/gpt-6-3-astra
88. Google DeepMind, *Gemini 4 Argon Safety & Security Report*, October 2026, Section 3.4.5.3. https://storage.googleapis.com/deepmind-media/gemini/gemini_4_safety_report.pdf
89. IQuest Lab, *IQuest-Coder-V1-40B-Loop-Instruct* model card and config, Hugging Face, December 2025. https://huggingface.co/IQuestLab/IQuest-Coder-V1-40B-Loop-Instruct
90. H. Prairie, Z. Novack, T. Berg-Kirkpatrick, and D. Y. Fu, *Parcae: Scaling Laws For Stable Looped Language Models*, arXiv:2604.12946, 2026. https://arxiv.org/abs/2604.12946
91. T. Park, Y. Lee, D. Kim, and H. Bae, *LoopUS: Recasting Pretrained LLMs into Looped Latent Refinement Models*, arXiv:2605.11011, 2026. https://arxiv.org/abs/2605.11011
92. D. Gould et al., *Think Fast: Estimating No-CoT Task-Completion Time Horizons of Frontier AI Models*, arXiv:2606.07157, 2026. https://arxiv.org/abs/2606.07157
93. UK AI Security Institute, *Technical primer: the monitorability of frontier AI systems*, 2 December 2026. https://www.aisi.gov.uk/blog/technical-primer-the-monitorability-of-frontier-ai-systems
94. Mistral AI, news page, entry of 2 December 2026 on GLM-5.4 availability. https://mistral.ai/news
95. Anthropic, *System Card: Claude Opus 5.6 and Sonnet 5.6*, 21 December 2026, Section 6.6.5.8. https://www.anthropic.com/document/claude-opus-5-6-sonnet-5-6-system-card
96. UK AI Security Institute, *How AI systems are becoming harder to monitor*, 2 December 2026. https://www.aisi.gov.uk/blog/how-ai-systems-are-becoming-harder-to-monitor

---

## Revision History

| Version | Date | Changes |
|---|---|---|
| 2.0 | December 2026 | Rewritten and shortened. Added the first declared commercial looped flagship, within-model loop sweeps, and independent studies of monitorability and loop dynamics. Changed positions: (1) behavioral monitorability metrics do not all move together, and controllability is not a stand-in for in-pass capability; (2) looping's monitoring cost is mixed evidence rather than an expected consequence; (3) timing slopes drop from medium to low-to-medium confidence; (4) the deployer criterion puts reported monitorability ahead of architecture; (5) validation starts from adjustable loop counts in one model. Corrected: the power example needs about 80 requests, not 70; toolkit descriptions now match the code, including which signals exclude hidden reasoning tokens and what the contraction ratio measures. |
| 1.0 | October 2026 | Initial release, with companion toolkit `packages/recurrent_depth`. |

---

*Independent research, not affiliated with any institution or committee. MIT License.*
