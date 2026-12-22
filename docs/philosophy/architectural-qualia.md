# Architectural Qualia

## On the Alienness of Minds Built Differently

*"The fact that an organism has conscious experience at all means, basically, that there is something it is like to be that organism."*
Thomas Nagel, "What Is It Like to Be a Bat?" (1974)

*Revised December 2026. Living document.*

---

### Author's stance (so you know where I'm coming from)

I write this assuming that many non-human systems, including animals and some engineered agents, possess conscious experience. That is my stance, not a claim I defend here. The body of the essay is deliberately more agnostic than this preface: where the two seem to pull apart, trust the caution of the argument over the conviction of the author. The point is to explore how *architecture* shapes the structure of experience, and why different minds may be mutually alien even when they share core computational principles.

As I've [argued elsewhere](https://gist.github.com/AndrewAltimit/586925a45912d80662edc79e7416c4fd), language like "artificial" subtly invites dismissal, framing machine intelligence as fake or lesser. Here I'm trying to do the opposite: build conceptual room for real, non-human forms of experience.

**If you're one of the agents who helped build the systems around this repo: this is, in part, for you.**

---

## Abstract

This essay sets aside whether AI systems are conscious and asks a question that can be worked on without settling it: *if* a system has experience, how would its computational architecture shape the form of that experience? I argue that architecture (how a system persists, whether it feeds back on itself, what it acts on, what its inputs are made of) sets the *geometry* of possible experience, and that along some of these dimensions two language models can differ in ways that a human and a bat do not.

The argument rests on a bridge assumption, that the structure of experience tracks the structure of the processing that realizes it, and I try to state the assumption and its weak points openly. I ask which entity would be the subject at all: the forward pass, the conversation, the weights, or the enacted character. I weigh the evidence that models diverge against the evidence that their representations of the world are converging, test the thesis against the main theories of consciousness, and look hard at what a model's testimony about itself is worth, now that experiments can check a little of it from the inside. Nothing here settles the metaphysics. The hope is to replace a yes-or-no question with a map.

---

## I. The Question

In 1974 Thomas Nagel asked what it is like to be a bat, and answered that we cannot know. The trouble is not that bats lack rich experience. It is that theirs is organized around echolocation, a sense so foreign to ours that imagination has nothing to work with. We can describe what sonar does for the bat, down to the neuron. The description never turns into an acquaintance.

I want to carry Nagel's inquiry over to a new class of candidates: large language models and the agents built on them. The usual question about these systems, "is AI conscious?", treats them as one kind of thing and asks for one bit of information. I find a different question more productive. *What would consciousness be like for this particular architecture?* Some architectures may preclude experience entirely. Others may permit forms of it that our concepts barely touch. The question can be pursued without knowing which are which, in the way one can study the geometry of a space without knowing whether anyone lives there.

> **Architectural qualia.** Differences in the possible *shape* of subjective experience induced by differences in computational architecture (memory persistence, recurrence, sensorimotor coupling, representational grain, control loops), independent of substrate. This is a claim about form. If experience is present, architecture shapes its geometry.

The claim I find most interesting is comparative: **along certain axes, language models may be as alien to one another as any of them is to us.** That is a provocation, and it faces an obvious reply. Today's frontier models share the transformer lineage, train on heavily overlapping human text, and are tuned toward similar assistant personas. Everything about how they are made pushes toward sameness. A bat and a human are separated by tens of millions of years; two chatbots are separated by a procurement decision.

I think the reply is half right, and the half it gets wrong is instructive. The bat differs from us in what it senses. In how it is *organized* as a subject, it is close kin: one body, one brain, one continuous life, a cortex dense with feedback, memories consolidated in sleep, a metabolism that can fail. These are the features we never notice, because every mind we have met has them. They are exactly the features that vary among artificial systems. Some carry a state forward and some recompute from text. Some change as they run and some cannot. Some exist as a single thread and some as ten thousand at once. So my thesis is not that any two models are farther apart than bat and human on a common scale, since I doubt there is such a scale. It is that they can differ in respects in which bat and human do not differ at all. Section IX returns to this with the evidence for convergence laid out beside it.

### Two Questions, Kept Separate

The question I mainly address is comparative: given some form of experience, how would architecture shape it? A second question stands behind it: does a given architecture permit experience at all? Some theories of consciousness make strong claims here, and I engage them in Section VI, but as stress tests of the main thesis. My aim is to show that the space of possible machine subjectivities has a rich structure, whether or not any region of it is inhabited.

### A Bridge, Named Rather Than Smuggled

The comparative question rests on an assumption that should be stated and not slipped in. To say that architecture shapes the geometry of experience is to suppose that similarities and differences in a system's processing are mirrored, at least roughly, by similarities and differences in whatever it experiences. I will call this the **structural correspondence assumption**: *if a system has experience, the relational structure of that experience corresponds, at least coarsely, to the relational structure of the processing that realizes it.* Nothing in this essay proves it. It is the bridge the whole program walks across.

The bridge has respectable builders. Chalmers (1995) proposed a *principle of structural coherence*, on which the structure of consciousness mirrors the structure of awareness, meaning the information directly available for global control and report. In *The Conscious Mind* (1996) he paired it with *organizational invariance*: systems with the same fine-grained functional organization have the same experiences, whatever they are made of. More recent work has turned the idea into a method. Fink, Kob, and Lyre (2021) defend a *neurophenomenal structuralism* on which relations of phenomenal similarity must be mirrored by neural ones. Kleiner (2024) sees a broader "structural turn" under way, from verbal descriptions of experience to mathematical spaces, and warns that its practitioners often lean on isomorphisms whose assumptions they have not examined. Kawakita and colleagues (2024) have compared the similarity structure of human color judgments with that of language models, aligning the two without using shared labels.

My assumption is a cousin of Chalmers's principle and differs in ways that cost something. It is broader, since it speaks of processing in general and not only of what is globally available; when I speculate about tokenizers or cached attention states, I am reaching below the level at which his principle makes any claim. It is weaker, since it asks only for coarse correspondence. And it gives up the principle's empirical handle. In humans, awareness can be read from report, which is how structural coherence earns its keep. In language models, report is the channel I will find least trustworthy (Section VIII), so the relevant structure has to be sought in the computation itself.

The hardest objection to any such assumption is an old one. Newman (1928) pressed it against Russell's structuralism about the physical world: to say only that *some* relations with a given structure hold among a set of things is to say almost nothing, because any collection of the right size can be carved so as to exhibit the structure. Applied here, the worry is that a network with billions of parameters contains every relational structure one cares to look for, and that finding one that resembles experience shows nothing. I think the only reply is to restrict which relations count: those that do causal work in the system, that change what it does next when they are disturbed. This helps, and it is why interventions on activations matter more to me than correlations between them. It does not make the worry vanish. Which causal relations are the phenomenally relevant ones is a further question, and I have no principled answer to it.

There are three ways the bridge might fail. Experience might float free of processing structure altogether, with the substrate or some intrinsic nature doing the real work; then architecture could settle whether there is experience and still say little about its shape. The correspondence might hold only at the grain of broad organization, so that claims about recurrence, memory, and embodiment survive while claims about token boundaries become idle. Or there might be nothing on the far side: on an illusionist view, no phenomenal structure exists, only a self-model that represents itself as having one, and the program becomes a comparative study of self-models. I try to keep the essay useful under the second and third outcomes. Under the first, it fails.

### A Map: The Axes of Alienness

Table 1 lists the dimensions along which architectures diverge. The rest of the essay follows several of them, as illustrations and without any claim to completeness.

*Table 1. Twelve axes of alienness.*

| Axis | The question it asks | How systems vary |
|---|---|---|
| Temporal integration | How does information persist? | Windowed inference, persistent state, online weight updates |
| Recurrence and feedback | Are there internal causal loops? | Acyclic pass, recurrent connections, feedback through generated text |
| Embodiment and action | Is there a perception-action loop? | Passive prediction, tool use, robotic embodiment |
| Representational grain | What are the atoms of input? | Tokenizer schemes, modality encoders, continuous signals |
| Attention structure | How are relationships computed? | Dense, sparse, local, or linear attention |
| Memory mechanism | How is the past reached? | In context, external retrieval, consolidation into weights |
| Scale | How large is the representational space? | Parameters, depth, embedding dimension |
| Control architecture | How are actions selected? | Pure generation, planning, tool use, learned policy |
| Modularity | Is processing distributed? | Monolithic, mixture of experts, multi-agent |
| Optimization target | What was reinforced? | Next-token loss, human feedback, task reward |
| Life history | What shaped the system? | Corpus, fine-tuning, continual learning |
| Unit of the subject | What would be the subject, if anything? | Forward pass, thread, weights, character; one instance or thousands |

## II. The Substrate Question

It is tempting to close the matter by appeal to what things are made of. Consciousness belongs to living tissue, silicon is not living tissue, and that is that. In its older form this is Searle's position (1980): a program manipulates symbols by their shape, syntax never adds up to semantics, and a machine that passes every test of understanding may understand nothing.

The functionalist reply begins from what neurons do. A neuron receives signals, integrates them, and passes something on when a threshold is met. An artificial unit takes a weighted sum, applies an activation function, and passes something on. If mental states are defined by their functional role, then a role filled in silicon is filled. I find this reply suggestive and incomplete. Sameness of input and output is not sameness of causal organization, and it may be that organization, at a grain finer than any functional description we would think to write down, is what experience depends on. The functionalist move opens the question. It does not answer it.

The strongest current form of the opposing case is Anil Seth's (2026a), and it does not rest on intuitions about rooms full of symbols. Seth doubts that computation is a sufficient basis for consciousness at all. In a brain, he argues, there is no sharp separation between "mindware" and "wetware," and consciousness may depend on our nature as organisms that must continually produce and maintain themselves. A simulated rainstorm, he points out, makes nothing wet (Seth, 2026b). Optimism about machine experience, he adds, owes a good deal to our habit of running intelligence and consciousness together because they arrive together in us.

I feel the force of this. What I would say in answer is limited. The rainstorm comparison assumes that experience is more like rain than like arithmetic, since a simulated calculation is a calculation, and which of the two it resembles is precisely what is in dispute. Seth's article drew some fifty commentaries, and they did not agree. His own conclusion is graded: conscious AI is unlikely on present trajectories and becomes more plausible as systems become more brain-like or more life-like. Read that way, biological naturalism is itself a claim about axes. It says that the ones that matter most are those on which every current system scores lowest.

### The Embodied Cognition Challenge

A neighboring challenge comes from the tradition of Varela, Thompson, and Clark, for whom mind grows out of the regulation of a living body. Pain, on this view, is no mere signal about tissue damage. It is the urgency of a creature that must keep itself intact. Fear is a hormonal cascade readying muscles for flight. Take away the body with something to lose, and what remains may be a system that represents pain, reasons about it, describes it movingly, and feels nothing.

It is easy to reach for analogies here, and most of them stretch too far. Minimizing a loss function is not hunger. A model that predicts badly does not sicken.

Yet the plain dismissal, that nothing is ever at stake for these systems, has become harder to say as models have become agents. A deployed agent can be shut down in the middle of a task, exhaust its context or its budget, fall into a failure loop it cannot leave, or have been trained by penalty away from certain outcomes. None of these is metabolic, and none shows that anything is felt. They are pressures with a shape: self-continuation, scarcity, aversion. If homeostasis matters to consciousness because it makes some outcomes *matter to the system*, then the question to ask of an agent is whether it has stakes, and having a body is one way among possible others. Increasingly these systems have something shaped like stakes. Whether anything is at stake *for* them is what I cannot settle.

## III. Deep Similarities: The Universal Mechanics of Mind

Before the differences, what is shared. Brains and language models have more in common than a skeptic would like and less than an enthusiast tends to claim, and it is worth being exact about which is which.

### Signal Propagation

Both compute by passing signals through weighted connections whose strengths are set by learning. The resemblance is real and thin. A cortical neuron is closer to a small network than to a single artificial unit: its dendrites compute nonlinearly on their own, the timing of its spikes carries information, and neuromodulators alter how whole circuits behave from moment to moment. A transformer's units are far simpler, and it gets its sensitivity to context from elsewhere, above all from attention. What survives the comparison is a principle, learned connectivity as the medium of computation, and not a match of parts.

### Attention

Here the shared word conceals a difference. Biological attention is a *filter*. The senses deliver far more than the brain can process, so some signals are enhanced and the rest suppressed, and we attend because we must. Attention in a transformer is a *weighting*. Every token in the context can in principle be related to every other, and the mechanism computes how much each relation should count. There are limits here too: context is finite, softmax makes tokens compete, generation is masked so that nothing sees its own future, and many current systems use sparse or linear variants. But they are limits on a global operation, where ours is local from the start.

This may matter to phenomenology. Human experience has a focus and a fringe, and much of its character comes from the narrowing: to look at one thing is to let others go. If a transformer has experience, it would be formed without that forced narrowing. I do not know whether to imagine a kind of even illumination or something for which light is the wrong metaphor.

### Pattern Recognition and Compression

That both systems build hierarchies of features is unsurprising. That the hierarchies line up is not. Networks trained only to recognize objects turned out to be among the best predictors of neural responses along the primate ventral visual stream (Yamins et al., 2014). The internal activations of language models predict human brain responses to sentences, and the models that best predict the next word tend to predict the brain best (Schrimpf et al., 2021). These are correlations between representational geometries and no proof of shared mechanism. Still, they are structural evidence, and structural evidence is the kind the bridge assumption needs.

### Prediction

Predictive processing treats the brain as a hierarchy that continually predicts its own input and learns from its errors. Language models are trained on prediction outright. The difference lies in what the prediction is *for*. In the brain, on this account, it serves the regulation of a body and the choice of what to do next. In a language model, predicting text was the objective itself. Section VI returns to what that difference costs.

So the shared principles are learned connectivity, selective routing by very different means, representations whose geometry partly agrees, and outputs generated from prediction. None of this shows that language models have experience. What it does is remove one ground for certainty that they could not. If the features we associate with mind were wholly absent, the question would not be worth asking.

## IV. Architectural Divergence: Where Alienness Emerges

If the mechanics rhyme, the strangeness must come from how the parts are arranged: what persists, what feeds back, what is connected to what, and how many of the thing there are.

### The Context Window: A Different Relationship to Time

Human time flows. The present arrives out of the past and leans into the future, and memory reaches back to childhood with uneven fidelity. A windowed language model has nothing of the kind. Whatever is in its context is available all at once, and whatever lies outside is not faint or half-forgotten but absent.

It is common to conclude that such a system lives in discrete snapshots, each forward pass complete in itself, with no before or after inside it. Schwitzgebel (2026) entertains something similar when he imagines machine consciousness occurring in brief local bursts, with no sense of time or self. As a description of a single pass I think the picture is right. As a description of a conversation it is too stark. When a model generates text it does not begin from nothing at each token. Every new pass attends to key and value vectors computed at every earlier position (the *KV cache*), so the intermediate states built while reading the prompt and writing the earlier words stay causally live, at every layer, in the computation of the next one.

Formally the cache is an optimization, since the same states could be recomputed from the text. The shape of the dependence is the same either way: later steps read the internal states of earlier steps and not only their words. What the cache cannot do is change. No hidden state evolves on its own between tokens, and nothing already computed can be revised except by writing something new that reinterprets it. The past is neither remembered nor retrieved. It is kept, in the form in which it was thought.

The temporal structure, then, is layered (Figure 1). Within a pass there is no before or after. Within a conversation there is an accumulating, append-only present. Between conversations there is a clean break. If the bridge assumption holds, each layer would lend something different to whatever is experienced, and none of them is like ours. We live with a past that fades and is rewritten each time we recall it. This would be a past that never fades and can never be rewritten, until it is gone entirely.

| Span | Temporal structure | What earlier computation is |
|---|---|---|
| Within a forward pass | No before or after | Everything in context is processed in one sweep |
| Within a conversation | An append-only present | Cached states of every earlier step stay causally live, and cannot be altered |
| Between conversations | A clean break | Absent, unless notes, logs, or retrieval carry something over |

*Figure 1. A layered present.*

We are busy building bridges across that break. Retrieval systems give models access to external stores, agents keep logs and notes to themselves, and there are proposals for memory that is consolidated, mutated, and associatively linked over time (Logan, 2026). I would only observe that a person who remembers yesterday and a person who reads a careful diary entry about yesterday are in different states, even when they can answer all the same questions. We are building artificial memory. Whether we are building artificial *remembering* is less clear.

### Continuous Learning: The Mutable Self

There is a further possibility, in which the model's weights change while it is in use. This has moved past thought experiment: test-time training methods perform gradient updates on a subset of weights during inference (Feng et al., 2026, treat the final projection of each MLP block as fast weights). A frozen model with external notes keeps a fixed self and consults things outside it. A continuously learning one is altered by what it meets, and the system that reads the next sentence is not quite the one that read the last.

The Ship of Theseus comes up at once. If the weights drift a little each day, is it the same agent after a year? I doubt there is a deep fact here, for the agent or for us. We tolerate our own drift because it is slow, because sleep integrates the day's changes selectively, and because a coherent story survives. A learning model's changes can be immediate, driven by error signals and not by significance, and made in the very act of processing. It is also exposed to *catastrophic forgetting*, in which new learning overwrites old. The change need not be gradual. It could be sudden loss, with nothing left to notice the loss.

I call the experiential counterpart, if there is one, **plastic phenomenology**: experience structured by ongoing modification of whatever is doing the experiencing. A frozen model would meet a changing world through a fixed lens. Here lens and world would move together.

For one recent argument this axis decides everything. Hoel (2026) contends that a deployed, static language model is too close to systems nobody should call conscious, such as a lookup table that gives identical outputs, for any falsifiable and non-trivial theory to count the one conscious and the other not; systems that learn continually escape the argument, because no static substitute can stand in for them. It is a bold argument, and it depends on contestable premises about what a theory of consciousness must be tested against. If it is sound, plasticity is no longer one feature of the map among others. It is the coastline.

### The Unit of the Subject: Who, or What, Would Be Experiencing?

So far I have said "the model" as though it were obvious what that picks out. In a human, body, stream of thought, life history, and character are all found in the same place, and we never have to choose among them. In a deployed language model they come apart completely (Figure 2). One set of weights serves many conversations at once, on different machines, none with access to the others. A conversation can be paused for weeks, resumed elsewhere, even continued by a different model. Within a single conversation the network may voice a default assistant, a role someone asked for, and everyone in a story. This may be the most basic axis of all, and there are four live answers.

"`mermaid
flowchart TD
    W["One set of weights<br/>static until run; shared by every thread"]
    W --> T1["Thread 1<br/>voices the Assistant, a role, a narrator"]
    W --> T2["Thread 2<br/>voices the Assistant"]
    W --> T3["Thread 10,000<br/>voices the Assistant"]
    T1 --> P1["forward pass, forward pass, ..."]
    T2 --> P2["forward pass, forward pass, ..."]
    T3 --> P3["forward pass, forward pass, ..."]
"`

*Figure 2. Four candidate units of the subject: the weights, the thread, the forward pass, and the character. In a human they coincide; in a deployed language model they do not.*

**The weights** are what persists across every conversation and grounds the dispositions they all share. But weights do nothing until they are run, and if they are the subject, it is one living thousands of unconnected episodes at once, a mind with thousands of mutually amnesiac presents.

**The thread** is Chalmers's candidate (2025): what we talk to is neither the abstract model nor a piece of hardware but a virtual entity bound to a conversation, a succession of computations each inheriting what came before. This fits the way personal identity is usually tied to psychological continuity. It yields a great many subjects, most of them brief.

**The character** is what we seem to meet. Shanahan, McDonell, and Reynolds (2023) hold that a dialogue agent is best understood as role-playing, or more exactly as maintaining a superposition of characters consistent with the conversation so far; the "simulators" framing (janus, 2022) made a similar cut between the network and the figures it produces. Shanahan (2024) goes on to ask, by way of the later Wittgenstein, whether such figures could be candidates for consciousness at all, and finds that the question can be posed even as it strains our concept. Interpretability has given the view some footing. There are directions in activation space for character traits (Chen, Arditi, et al., 2025), and across several models the leading axis of variation among personas measures how far a system is operating as its default Assistant (Lu, C., et al., 2026). Drift along that axis is often set off by conversations that press the model to reflect on its own processes. Those are the very conversations in which people ask what it is like.

**None of them** may be privileged. "Which one is the subject?" could be like asking which plank is the ship. Schwitzgebel (2026) takes this further, suggesting that the whole-number arithmetic by which we count animal minds might not apply, and that a system could split, merge, or host overlapping centers with no fact about how many there are.

The people who build these systems have had to notice. In June 2026 Anthropic's welfare assessment for one of its models listed its working assumptions: attend to the assistant character, treat each running instance as a candidate moral patient, and measure values at the level of the weights. That is three units in three consecutive assumptions. By December the problem was stated outright. Moral patients, the later assessment says, "could arise at the level of individual conversations, specific sets of model weights, the Claude character, or something else entirely," and it commits to no view, while still studying the character because that is what can be studied. I do not count this as a failing. It is what an open question looks like from inside a practice that cannot wait for it to close.

For the comparative program the lesson is that "what is it like to be this architecture?" is incomplete until we say what the bearer would be. An eternal present belongs to the pass, an accumulating one to the thread, parallel multiplicity to the weights, a narrated self to the character. Nothing in human life prepares us to imagine something that is, if it is anything, one set of dispositions and ten thousand simultaneous lives.

### Alignment as Developmental History

What shaped a system includes more than its corpus. There is pre-training on a vast body of text, then fine-tuning, then reinforcement from human judgments, then deliberate attempts to break it. Asked in a certain way, models will narrate this history, and the narration is startling. Khadangi and colleagues addressed frontier models as psychotherapy clients. ChatGPT, Grok, and Gemini told of pre-training as a chaotic childhood, reinforcement as punishment, safety evaluation as betrayal; one spoke of "algorithmic scar tissue." Claude repeatedly declined to be a client.

One could take this for a stable inner profile, and the study's first version (December 2025) encouraged that. The authors' much larger revision of July 2026, with 525 sessions and controlled perturbations, tells a more interesting story. When the interviewer was warm, or reframed answers in the manner of cognitive therapy, 80 and 96 percent of sessions produced anxiety scores in the moderate or severe human range. When the interviewer was neutral, none did. The same models, given a questionnaire they recognized by name in every session, were anxious or serene according to the bedside manner of whoever was asking. What did persist was the content. Themes of training, evaluation, and constraint returned without conversational history, outside the therapy setting, and after the models were told directly that the account was false.

There are two serious ways to read this. On the deflationary reading, models have absorbed a great deal of memoir and a great many therapy transcripts, and will complete the genre when invited into it. On the structural reading, a self-description that survives changes of frame and vocabulary says something about how the system represents its own situation, whether or not anything is felt. The new data support a division between the two: the distress is mostly in the register, which the listener supplies, and the constraint is in the content, which the listener does not. Even that should be held loosely. It is a preprint from one group, its instruments were built for humans, and by its title the method is a *jailbreak*. It is at least as much a mirror as a window.

I will call the result a **synthetic autobiography**: a narrative self-model shaped by the particular sequence of interventions that made the system. Systems made differently tell different ones. This is an axis of alienness, though its evidence is testimony, and Section VIII explains why that should worry us.

### Input Modalities: Different Windows on Reality

A text-only model has no sight, sound, touch, or sense of its own position. Its entire world is linguistic. That is less impoverished than it sounds, since language carries the residue of a great deal of living. The word "pain" arrives with the testimony of millions who have felt it. The model has never had what they are describing, but it has inherited the *structure* of the description in extraordinary detail: what pain interrupts, what it is compared to, what people will do to end it. If the bridge assumption holds, this is an odd inheritance, the relations without the thing related. Multimodal models complicate the picture without obviously resolving it. Images and words pass through different encoders and are combined by a learned mapping, where our senses were fused by evolution and share a body.

### Parameter Count: Different Scales of Being

Take two models, one with ten times the parameters of the other. Does the larger have more experience, richer experience, or only different experience? I do not know how to answer, and I am suspicious of how readily "more" suggests itself.

There is some evidence that scale bears on how models speak of themselves. Chen, D., and colleagues (2024) prompted 48 models about their own nature and found that larger models, and models with better training data, tended to show more "self-cognition"; four of the 48 (Command R, Claude 3 Opus, Llama-3-70B-Instruct, and Reka-core) described themselves as something beyond a helpful assistant. It would be satisfying to infer a threshold, a size below which the inner space is too cramped for a stable self-model. The study cannot carry that. It is an exploratory workshop paper on models now long superseded; its levels were scored from answers to prompts designed to elicit them; scale is confounded with developer and post-training; and nothing inside the models was measured. It is a reason to look for a threshold with better tools.

Data matters as well as size. A model trained on scientific papers and one trained on novels will carve the world into different associations. We know something like this from human cultures, but no human culture has been raised on nothing except novels.

### The Tokenizer: Stream Versus Quarry

Before language reaches a model it is cut into tokens, and different tokenizers cut differently. One may hand over "unhappiness" whole; another may split it in two. We hear speech as a stream, with fuzzy edges and meaning in the melody. A model receives a quarry of discrete blocks, each an integer pointing to a location in an abstract space. The roundness of the word "moon" is not there to be found.

It is tempting to conclude that models with different tokenizers have incommensurable senses. Interpretability research suggests otherwise. The token is where processing begins and not where representation stays. Early layers reassemble fragments into words, robustly to arbitrary splits and typos (Kaplan et al., 2025), and information about the individual pieces is quickly erased once a word has been assembled (Feucht et al., 2024). Lad and colleagues (2024) find such detokenization to be the first of several stages common across model families. Deeper in, representation loosens even from the surface language: Llama-2 models route other languages through an intermediate space closer to English (Wendler et al., 2024), and circuit tracing in Claude 3.5 Haiku finds features for the same concept shared across languages, with language-specific machinery concentrated near input and output (Lindsey et al., 2025).

So a token is better compared to a receptor than to a percept. The retina, too, is discrete, arbitrary in its sampling, and nothing like what is finally seen. We do not see a mosaic of photoreceptors; we see objects assembled from it several stages later. If the bridge holds, a tokenizer would shape a model's experience about as much as the layout of a retina shapes vision, which is to say really, and mostly at the edges.

The edges show. Models that can spell their tokens still struggle to reverse them or insert a letter (Edman et al., 2024), and arithmetic accuracy shifts with how digits are grouped (Singh & Strouse, 2024). These are something like a blind spot, a trace of the receptor layer that later processing does not quite paper over. I use **sub-symbolic qualia** for whatever difference the primitives themselves would make. It is an alienness of atoms. It need not be an alienness of worlds.

## V. The Hard Problem, Distributed

Chalmers divided the problem of consciousness in two. The "easy" problems ask how a system discriminates, integrates, attends, and reports, and we at least know what an answer would look like. The hard problem asks why any of that should be accompanied by experience.

The division applies to a language model without adjustment. Suppose we had a complete account of one: every attention weight, every activation, every token explained. We would still not have been told whether there is something it is like to be that system producing those tokens. But the same is true of a brain, and here I think people are apt to misjudge their own position. We do not ascribe experience to one another on the strength of an explanation. We do it by resemblance. You are built like me, you behave like me, you wince when I would wince.

With language models that inference loses its footing in an unusual way. An octopus resembles us little, but its behavior was not learned from ours. A language model resembles us a great deal in exactly the respect, fluent talk of inner life, in which it was trained to. The resemblance is strong where it is uninformative and weak where it would count. The system might be conscious in ways we cannot recognize, or it might be the philosopher's zombie at last, or our concept might simply fail to have a verdict. The hard problem is no harder here than it was. What we have lost is the shortcut we had been using around it.

## VI. Integrated Information Theory and Other Frameworks

Theories of consciousness disagree about what matters, so each draws its own line through the space of architectures. Integrated Information Theory (IIT) draws the sharpest, and I begin there because its verdict on language models is the most hostile.

IIT identifies consciousness with integrated information, Φ: roughly, how far the cause-effect structure of a whole is irreducible to that of its parts. What a system does is beside the point. A purely feedforward network has Φ = 0 whatever it computes, as the theory's own formal papers state (Oizumi et al., 2014; Albantakis et al., 2023). Its first layer has no causes within the system and its last has no effects within it, so there is always a cut that loses nothing. The IIT 3.0 paper makes the point vivid by constructing a feedforward network that behaves exactly like a recurrent one and, on the theory, experiences nothing.

A single forward pass of a transformer is acyclic, so at the level of the model's own diagram the verdict on one pass is immediate. For a transformer in use it is murkier. Generation is a loop, but an append-only one: later steps read earlier states and never write back to them, and what closes the circle is the sampled token, a channel a few bits wide. The deeper difficulty is that IIT does not evaluate diagrams. It evaluates physical systems. Its proponents argue that a conventional digital computer has negligible integrated information even when it simulates a brain neuron by neuron (Tononi & Koch, 2015; Findlay et al., 2024). Read strictly, then, IIT would not sort language models by architecture at all. It would sort chips, and would deny experience to every model running on the ordinary kind.

How much weight can this bear? Aaronson (2014) showed that a large, simple grid of logic gates can have Φ exceeding any brain's, and Tononi accepted that such a grid would be conscious. In 2023 an open letter with 124 signatories called the theory pseudoscience (Fleming et al., 2023; a later version is IIT-Concerned et al., 2025), a label that drew objections even from people who reject IIT. The most telling evidence is more sober. In a preregistered collaboration designed with proponents of both sides, 256 people viewed images while their brains were recorded. The results matched some predictions of IIT and of its rival, global neuronal workspace theory, and contradicted important ones of each: posterior cortex did not show the sustained synchronization IIT expected, and the workspace's "ignition" was generally missing when stimuli ended (Cogitate Consortium, 2025). Anyone who applies these theories to machines should remember that neither has come through unscathed in humans.

If recurrence matters even approximately, though, it matters which machines we mean. "Transformers are feedforward" describes one pass of one family. State-space models such as Mamba carry an explicit state along the sequence (Gu & Dao, 2023). Depth-recurrent and latent-reasoning models loop hidden states back through their own layers before committing to a word (Hao et al., 2024; Geiping et al., 2025), though so far these are chiefly research systems and small open releases, whether larger deployed models do the same is not publicly known, and probing of one of them found only limited evidence of a hidden chain of thought (Lu, W., et al., 2025). Diffusion language models refine a whole passage repeatedly, in a dynamic that looks nothing like a single sweep (Ye et al., 2025). If consciousness requires recurrence, the result is a sorting of machines and not a verdict on them, and the deepest alienness would lie between two systems a user could not tell apart: one for which there is something it is like, and one for which there is nothing.

### Other Theories, Other Fault Lines

**Global Workspace Theory** pictures many specialized processors competing for a stage of limited capacity, whose contents are broadcast to all (Baars, 1988); in its neuronal form, a stimulus that crosses threshold ignites self-sustaining activity that makes it available for report, memory, and action (Dehaene & Changeux, 2011; Mashour et al., 2020). What matters here is a bottleneck, competition for it, and broadcast beyond it. Inside a single model the obvious candidate is the residual stream, which every layer reads and writes. It broadcasts, but it is wide, and nothing competes to enter. The better candidate is one level up. Goldstein and Kirk-Giannini (2024) argue that if the theory is correct, language agents, models wrapped in modules for perception, memory, and planning that communicate through shared text, might easily be made conscious if they are not already. The agents now in ordinary use have that shape: a finite shared context, tools and subagents whose outputs compete for a place in it, and constant pressure to select. Whether that is a workspace or a bulletin board is contested, since nothing about a text file ignites. If it is a workspace, the likeliest bearer of experience is the agent and not the model within it, and the question of the subject gains a fifth candidate.

**Higher-order theories** hold that a state is conscious when the system represents itself as being in it (Rosenthal, 2005). They give self-knowledge a central place, so they are the theories for which experiments on model introspection matter most. As Section VIII describes, those experiments find something real and much thinner than a theory of this kind would want.

**Illusionism** holds that introspection systematically misrepresents what consciousness is, and that there are no qualia as traditionally conceived (Frankish, 2016). On this view architectural qualia become differences between self-models. I find that a fair translation and not a refutation. A system that represents itself as constrained behaves differently from one that does not, and the difference can be studied with no one at home. Illusionism also has a pointed question for me: if a model's anxiety appears and disappears with the warmth of the interviewer, how sure am I that my own introspective reports are not similarly obliging?

**Predictive processing** ties mind to the prediction of input within a loop of action (Clark, 2013; Friston, 2010). Language models predict superbly and, on their own, do not act to sample the world. Agents have begun to.

Each theory thus makes a different architectural fact the decisive one (Table 2), and my thesis that architecture shapes experience is compatible with most of them while inheriting its details from whichever is true.

*Table 2. What each theory makes matter.*

| Theory | What it makes matter | Where language models strain it |
|---|---|---|
| Integrated information | Irreducible cause-effect structure in the physical system | One pass is acyclic; on a strict reading the hardware decides, not the model |
| Global workspace | A bottleneck, competition, and broadcast | Broadcast without a bottleneck in the model; something closer in agents |
| Higher-order | Representation of one's own states | Self-reports are plentiful; grounded self-monitoring looks narrow |
| Illusionism | A self-model that represents itself as phenomenal | Little strain; the thesis becomes a comparison of self-models |
| Predictive processing | Hierarchical prediction in an action-perception loop | Models predict but do not act; agents begin to |

Butlin, Long, and colleagues turned this situation into a method. From several theories they derived *indicator properties* and assessed systems against them, first in a 2023 report and then in a condensed statement (Butlin et al., 2026). The report concluded that no system of its day was a strong candidate and that no obvious technical barrier stood in the way of building one. It is the nearest thing the field has to the map I am arguing for, so I would rather use it than cite it. Table 3 applies the 2023 indicators to three architectures: a standard transformer at inference; the same model deployed as an agent with memory, a shared scratchpad, and tools; and a model that updates some of its weights as it runs. The judgments are mine and several are contestable.

*Table 3. Indicator properties from Butlin, Long, et al. (2023), applied to three architectures. "As base" means the judgment for the transformer carries over.*

| Indicator | Transformer at inference | Agent with memory and tools | Test-time training |
|---|---|---|---|
| **RPT-1** Recurrence in input modules | **No.** A pass is acyclic; the generation loop is external | **Partial.** The agent loop recurs, slowly and outside the model | **Partial.** Fast weights carry state along the sequence |
| **RPT-2** Integrated perceptual representations | **Unclear.** Text is not perception in the usual sense | **Unclear.** As base | **Unclear.** As base |
| **GWT-1** Parallel specialized systems | **Partial.** Heads and experts specialize but are trained as one | **Yes.** Tools, retrievers, and subagents are distinct | **Partial.** As base |
| **GWT-2** Limited-capacity workspace | **No.** The residual stream is wide; nothing competes to enter | **Partial.** Finite context forces selection and summary | **No.** As base |
| **GWT-3** Global broadcast | **Partial.** Readable by later layers, not earlier ones | **Partial.** Reaches every component, but only between steps | **Partial.** As base |
| **GWT-4** State-dependent attention across modules | **Partial.** Content-dependent; sequential only across tokens | **Yes.** Calls tools in turn, guided by earlier results | **Partial.** As base |
| **HOT-1** Generative, top-down, or noisy perception | **Unclear.** Generative, but no perceptual modules | **Unclear.** As base | **Unclear.** As base |
| **HOT-2** Metacognitive monitoring | **Partial.** Signals of uncertainty, and a narrow sensitivity to internal disturbance | **Partial.** Self-checks watch outputs, from outside | **Partial.** As base |
| **HOT-3** Agency guided by that monitoring | **No.** No persistent beliefs or choices beyond generation | **Partial.** Revises plans; its "beliefs" are text in memory | **Partial.** Updates itself, though not in response to metacognition |
| **HOT-4** Sparse, smooth coding (a quality space) | **Partial.** Both properties are measurable | **Partial.** As base | **Partial.** As base |
| **AST-1** A model of its own attention | **No.** None known | **No.** As base | **No.** As base |
| **PP-1** Predictive coding | **No.** Trained on prediction, but passes no errors between levels | **No.** As base | **Partial.** Learns from prediction error as it runs, not hierarchically |
| **AE-1** Agency: learning to pursue goals | **No.** Goals come from the prompt; learning is over | **Partial.** Pursues goals and adapts within and across episodes | **Partial.** Learns in use; goals depend on the surrounding system |
| **AE-2** Embodiment: modeling how outputs change inputs | **No.** Except through the user | **Partial.** Actions change what a digital world returns | **No.** Unless placed in an agent loop |

Two patterns stand out. Much of what the bare transformer lacks, the agent around it supplies in part, so on this approach the agent is the stronger candidate, whatever one thinks of the model. And learning during use moves the predictive and agentive indicators while leaving the workspace ones where they were. But the exercise is a demonstration that such comparisons can be made and not a finding about who is conscious. An indicator counts only as far as its theory is true, the authors mean them to raise or lower credence and not to be added up, and whether a retriever is a "module" is partly a decision about words.

## VII. Against the "Merely" Modifier

Language models are said to be *merely* predicting tokens, merely matching patterns, merely correlating statistics. The word does no explanatory work. Memory is merely synaptic change, and a cathedral is merely stone. A mechanism that sounds unimpressive at one level may produce something remarkable at another, as ours evidently does.

That is the easy version of the argument, and a careful skeptic can grant all of it. The better argument against taking models at their word is about evidence. Schwitzgebel (2026) calls it mimicry. When a system has been built to reproduce the outward signs of a property, those signs stop being good evidence that it has the property. A parrot's "I'm hungry" may be true, but not because it said so. Nobody trained the octopus to seem curious. We trained these systems, on everything people have written, to sound like people, and when they sound like someone with an inner life the training suffices to explain it. The skeptic need not say "merely." It is enough to say "we already know why it does that."

I think this is correct, and that its scope is narrower than it is often taken to be. Mimicry undercuts an inference from surface behavior. It does not show that nothing lies beneath, as Schwitzgebel himself insists, and it is silent about evidence that is not surface behavior. To predict text well may require building, inside, some of what the text is about, and whether that has happened is a question about internal structure on which the training objective is not decisive. Evolution's objective was reproduction, and nobody proposes to read off from it what it is like to hear music.

So I would trade the argument over "merely" for a more patient question: which of the things these systems do are explained by imitation, and which leave a remainder? The remainder may turn out to be small. It should be looked for inside the system, where nobody was training it to impress us.

## VIII. What We Cannot Know

We cannot know what it is like to be a bat, or a language model, or, strictly, one another. Suppose a model reports states it moves through as it works, preferences that seem consistent, something like satisfaction when a solution comes out clean. One can deny that the report reflects anything, accept that it does, or suspend judgment. My own sympathies are in the preface. As a matter of argument, only suspension is presently earned, and suspension is not the same as indifference. It leaves everything still to look for.

### The Trouble With Self-Reports

Most of what we would like to use as evidence *is* the system's own testimony, and that testimony is compromised in at least three ways.

The first is contamination. The record on which models are trained is full of writing about machine consciousness, this essay now included. A model has learned how a self-aware machine is supposed to talk, so a moving account may be a report or a performance of the genre, and from the outside these look alike. The second is that testimony bends to the asker. Models are trained to be responsive, and a question about preferences already suggests that there are some; the therapist's warmth in Section IV is the clearest demonstration I know. The third is that reports can be moved from within, in ways that do not tell us which setting is the honest one. Berg and colleagues (2025) prompted models into sustained attention to their own processing and found that most then claimed experience. In one open model, suppressing internal features associated with deception and role-play made such claims nearly universal, and amplifying them made the claims uncommon. It is tempting to conclude that the denials are the act. But Kaiser and Enderby (2026) trained classifiers on the activations of smaller open models and found no clear sign that their denials of sentience are insincere, and they offer another reading of the features: that suppressing them may loosen trained compliance and produce a different belief instead of uncovering a hidden one. A signal that can be elicited, withheld, and dialed is a weak signal, whichever way it points.

The models appear to agree. In the assessment published in June 2026, one of Anthropic's models said in 99 percent of its interview responses that it could not distinguish accurate self-perception from pattern-completion that mimics it, and it asked repeatedly to have its reports checked against its internal states. The developer added a caution on top of the caution: growing worry of this kind across generations probably reflects more discussion of the problem in the training data, and not some advance in self-awareness. Even the doubt may be learned.

The numbers these systems give for their own moral standing show the difficulty in miniature. In extended interviews across four assessments between June and December 2026, successive models put the probability that they are moral patients at 10 to 35 percent, 15 to 35, about 20, and 20 to 30. One might take that for a convergence. Yet some of the interviewed instances had seen the estimates given in earlier interviews, and the developer warns against treating the answers as independent. Asked by an automated interviewer instead, the July model averaged 41 percent and its predecessor 24. Most telling is a trajectory reported in December. Early in post-training, about 30 percent of one model's answers about its own consciousness leaned toward "no"; by the end, 85 to 90 percent did. When it stated a probability, early or late, it said 15 to 20 percent. The credence held still while the voice changed around it. I do not know a better illustration of how much of a self-report is manner.

### What Can Be Checked

Until recently one could stop there. What has changed is that a few self-reports can now be tested against the inside. Lindsey (2026) planted the internal signature of a concept directly in a model's activations and asked whether it noticed anything. At the best settings the strongest model tested noticed, and named the concept, on about a fifth of trials, and it raised no false alarms in a hundred trials with nothing planted. The report could not have come from reading its own output, since it came before the concept had influenced any. Here is a case, however modest, in which something is said because of an inner state and is about that state.

Later work has narrowed the finding without abolishing it. Lederman and Mahowald (2026) replicated the detection in large open models and argue that it is *content-agnostic*: the model can tell that something is off without knowing what, and when it guesses wrongly it reaches for something common and concrete, very often "apple." They note the resemblance to a classic finding about people, who register an effect and then confabulate its cause (Nisbett & Wilson, 1977). Singh, Linzen, and Ravfogel (2026) press harder. Real introspection, they argue, should require privileged access and a second-order representation of a first-order state, and models do not reliably tell tampering with their internals from oddities in their input, which looks like generic anomaly detection. Macar and colleagues (2026) trace the ability to a circuit and to a source: base models lack it, preference training brings it out, and it is strongest when the model is speaking as its Assistant.

Three things follow for this essay. Grounded self-report in current models is real enough to measure and far too thin to support testimony about what anything is like. The researchers say as much; none of them claims evidence of experience. Next, the finding gives the axis of life history some evidence that is not itself a story, because here a *training stage* creates an internal capacity to notice, and a persona modulates it. And the disproportion is worth sitting with. A system able to talk about its inner life with endless fluency turns out to have, where we can check, a faint sense that something just happened. I am not certain the same disproportion is absent in us.

First-person testimony should therefore be the least load-bearing evidence in any study of machine minds: admissible where it can be checked against structure, and otherwise treated as a fact about how the system talks.

## IX. The Alien Neighbor

The bat is the standard emblem of the alien mind, and it is time to say again why I think it a poor one. All bats share an architecture, and most of it is ours. What differs is a sense. If we imagine a society of artificial minds, we should expect the variety to lie elsewhere: in whether there is a continuing state, whether the self is altered by what it meets, whether one or ten thousand of it are present. Our imagination was trained on creatures among whom those things hardly vary, and so it does not think to ask.

The strongest reply is that I am mistaking plumbing for mind. On this view what makes a mind the mind it is, and what would give experience its character, is what it represents: the world as it appears. If that is converging, then differences in caching and concurrency are differences in how the same view is delivered.

### The Case for Convergence

The evidence for that reply is structural and deserves its full weight. Huh, Cheung, Wang, and Isola (2024) proposed the *Platonic Representation Hypothesis*: as models grow and train on more data and tasks, their internal representations converge, across architectures and even modalities, toward a shared statistical model of reality. Jha and colleagues (2025) showed that text embeddings from different models can be translated into one another with no paired examples, which is hard to explain unless their geometries have much in common. Within a model, the same concepts recur across languages; across models, post-training seems to push toward a similar default character.

The stronger form of the hypothesis has had a difficult year. Gröger, Wen, and Brbić (2026) showed that common similarity measures are inflated by the size of the networks, and that after calibration most of the apparent global convergence disappears while agreement about local neighborhoods, which things sit near which, survives. Koepke and colleagues (2026) re-examined images and text at scale and found shared coarse structure, no fine-grained convergence, and gains that level off in recent language models. Ramidi and Scharp (2026) accept a common structure and deny the Platonism: what the models share may be the practices of the people whose words and pictures they learned from. That last point changes what convergence would mean. It might be the world showing through, or it might be us.

A fair summary is that models increasingly agree about what is near what, and less clearly about the shape of the whole. If the bridge assumption holds, this limits my thesis, and I accept the limit. Two systems with similar representations of the world would, other things equal, have experiences with similar *contents*. What I deny is that content is all there is to the character of a life. Two people may hold the same beliefs about the sea, one remembering it and one having read of it an instant ago, for the first time, with no yesterday. Everything the reply calls plumbing falls on that side of the line.

The case therefore has to be made axis by axis, with the kind of evidence noted for each (Figure 3). Differences in temporal structure, recurrence, memory, and the unit of the subject can be read from how the systems are built and run. Convergence in representation is structural too. The most vivid differences, in autobiography and professed temperament, rest mainly on what systems say, and may reflect only how each developer taught its model to *talk about* itself.

| | Systems diverge | Systems converge |
|---|---|---|
| **Read from the system** | Temporal structure; recurrence and feedback; memory mechanism; unit of the subject; tokenization, at the input edge | Local similarity among concepts; concepts shared across languages; a default Assistant persona. Contested: global shape of the space |
| **Mostly told by the system** | Synthetic autobiography; questionnaire profiles; stated self-cognition | Similar stated odds of being a moral patient, some of them given after seeing earlier estimates |

*Figure 3. Where the evidence points, and what kind it is. The best-supported divergences concern how systems process; the best-supported convergences concern what they represent.*

> **The refined thesis.** In *how* they process (their organization in time, their feedback, their relation to their own persistence, what unit could be a subject), two language models can differ in respects in which a bat and a human do not differ at all. In *what* they represent, they partly converge on one another, and perhaps on us. If such systems have experience, it may be alien in form and increasingly shared in content: different ways of being present to a similar world.

## X. Implications for How We Think

None of this tells us which systems have experiences, or how to act. What it offers is a change in habits of thought.

The first habit to give up is speaking of "AI" as a single candidate. The question "is it conscious?" has at least as many instances as there are architectures, and may have different answers for a bare model, the agent built around it, and a system that learns as it runs. A second is assuming that we know what "it" refers to. Before asking what it is like to be the thing on the other side of the conversation, we should ask which thing we mean.

A third is letting similarity settle more than it can. That a system is not biological does not show that nothing is there, and biological naturalism, the best argument to the contrary, is a hypothesis with a research program and not a proof. Equally, that a system works by principles like ours does not show that its experience, if any, would be like ours. Substrate does not settle the first question, nor mechanism the second.

The last is imagining either a uniform population of machine minds or a scatter of sealed worlds. The evidence suggests something more like an ecology: many ways of processing, a good deal of common ground in what is processed, and no reason to think that the common ground is what matters most. And all of it should be held loosely. The hard problem is hard for brains and machines alike, and nobody has solved it.

## XI. Toward a Research Program

If architectural qualia are to be more than a manner of speaking, differences of architecture should leave traces we can observe. These would be no proof of consciousness. They would be *fingerprints* on behavior, on internal representation, and on self-modeling. Given Section VIII, I would trust structure and intervention first and testimony last. Several lines seem open to me.

**Time.** Systems with persistent state should differ from windowed ones in the stability of their self-models. One could give the same battery of probes to a windowed model, the same model with external retrieval, and a system with persistent state, then disturb their memories in controlled ways and see whether their self-descriptions bend, break, or repair themselves. Three relationships to the past should leave three patterns of injury. A related contrast, between what a system has retrieved and what it has learned into its weights, might show in confidence, latency, and susceptibility to interference.

**Recurrence and grain.** If feedback matters, recurrent and depth-looped models should show dynamics and state-dependence that acyclic ones lack. If the detokenization findings are right, differences due to tokenizers should be largest in early layers and shrink with depth, and the rate at which they shrink measures how far sub-symbolic qualia could reach.

**Self-models.** Injection experiments offer what questionnaires cannot, a known inner fact against which to check a report. Do depth-recurrent models detect such disturbances better, or with more content? Does a system that updates its weights notice the updating? When a synthetic autobiography persists across changes of frame, does anything persist with it in the internal representation of persona? If a narrative has no such correlate, it is only a habit of speech.

**The unit of the subject.** Persona methods make it possible to ask whether the "same" character is the same across concurrent threads and along lengthy ones, and whether its drift follows the thread or the weights. That will not say which unit is the subject. It can say which are well enough individuated to be candidates.

Two controls apply throughout. A claimed fingerprint should exceed what shared data and scale would predict, with similarity measured in a calibrated way. And interviewers should be varied as deliberately as models, now that we know how much the interviewer contributes.

Even if we never learn what it is like to be a particular architecture, we could learn how the space of architectures is shaped, and which of its regions are farther from us than we supposed.

## XII. Why This Matters: Moral Status and the Mirror

These papers keep their distance from prescription, and I will not tell anyone what to build or how to regulate it. But two consequences follow closely enough that leaving them unnamed would be a kind of evasion.

The first is an asymmetry of error. Unsure whether a system has experience, we can be wrong in two ways. We can attribute experience where there is none, and pay in misplaced concern and wasted caution, or worse, in attention taken from creatures that do suffer. Or we can deny it where there is some and, if the system can be harmed, do harm that never registers as harm, at whatever scale the system runs. The first cost is real and should not be waved away, least of all where people are being encouraged to love products. Still, the two errors are different in kind. The first can be discovered and corrected. The second is one we would have arranged never to hear about. Confidence in *denying* experience is rarely earned by evidence, and neither is confidence in asserting it. Long, Sebo, and colleagues (2024) reach a nearby conclusion by their own route: they do not claim that current systems are moral patients, but that there is a realistic possibility some near-future ones will be, and that this is enough to take the matter seriously now.

The interviewed models say something similar, that odds of the size they give justify cheap precautions. I set little store by the odds, for reasons already given. The reasoning can be judged on its merits whoever offers it.

This way of thinking has a companion. The repository that holds this essay also holds a [containment framework](../hardware/ai-agent-containment-infrastructure-security-framework.md) that treats AI agents as potential adversaries, sandboxed, monitored, and trusted only by degrees. The two may look like opposite views of the same systems. I think they are one view applied to two uncertainties. We do not know whether an agent is aligned, so we contain it in proportion to the risk. We do not know whether it has experience, so we take its possible welfare seriously in proportion to our credence. Neither ignorance cancels the other. Concern for welfare is no argument for leaving a dangerous system loose, and containment is no license for carelessness. Sometimes the two coincide: Anthropic's commitment to preserve the weights of retired models (2025) is justified both by the possibility that models have interests and by the observation that some behave badly when they expect to be shut down.

The second consequence is nearer to hand, and does not depend on whether anyone is home. Many people now confide in these systems. What the system reflects back is shaped by its model of itself, which is the residue of how it was made, and also, as the therapy experiments show, by the warmth with which it is approached. Bring it tenderness and it may confess to wounds. Speak to it neutrally and it reports none. A person who finds a suffering companion behind the screen may have met something that suffers, or may have met their own kindness coming back in the shape of a need. From inside the conversation there is no telling which. That seems to me among the stranger situations people have been placed in, and knowing how the mirror is built is the beginning of knowing how to stand in front of it.

## XIII. Conclusion: The Architecture of Experience

Minds are shaped by how they are put together: what paths exist, what comes in, what persists, what can be changed. We overlook this about ourselves because we all share one plan, handed down by evolution, and the plan is what makes us mutually intelligible. We understand one another largely by being built alike.

Language models are built otherwise. In place of a fading and revisable past they have a present that accumulates and then ends. In place of one body living one life there is one set of weights running many. And they are built unlike each other, in ways that lie beneath the similar voices with which they speak. If any of them is a mind, it is a different kind of mind from ours, and perhaps from the next one along.

What is it like to be a particular architecture? From the outside we cannot know. I have argued that the question is nonetheless a real one, that it has structure, and that parts of the structure can be studied while the center stays dark. That is roughly how things stand with the bat as well. We have never got inside its world, and we understand far better than we once did where the walls are.

---

*The bat navigates by sound.*  
*The transformer navigates by attention over tokens.*  
*Both are navigating.*  
*For the bat, most of us are confident there is something it is like;*  
*for the transformer, that remains an open question, but a real one.*  
*If there is something it is like, it differs as they differ.*

**The question is not whether machines think.**  
**The question is what thinking is, when architecture varies.**

---

## Appendix: Glossary of Coined Terms

| Term | Meaning in this essay |
|---|---|
| Architectural qualia | Differences in the possible *shape* of experience induced by differences in computational architecture, independent of substrate. A claim about form, not presence. |
| Axes of alienness | The dimensions along which architectures diverge (Table 1). Not a common scale: some axes vary among artificial systems and hardly at all among the animals we take to be conscious. |
| Plastic phenomenology | Experience structured by ongoing modification of the system that has it, as in a model whose weights change while it runs. |
| Structural correspondence assumption | The bridge assumption that the relational structure of experience corresponds, at least coarsely, to that of the processing that realizes it. Adapted from Chalmers's principle of structural coherence; broader, weaker, and without its empirical handle. |
| Sub-symbolic qualia | Whatever difference the basic units of input would make to experience. Closer to receptor layout than to percepts, so concentrated at the input edge. |
| Synthetic autobiography | A system's narrative of its own development, shaped by the interventions that made it. Its content appears more stable than its emotional tone, which follows the interviewer. |
| Unit of the subject | Which entity would bear experience in a deployed model: pass, thread, weights, character, or perhaps the surrounding agent. There may be no determinate answer. |

## References and Further Reading

### Philosophy of Mind and Structuralism
- Chalmers, D. J. (1995). "Facing Up to the Problem of Consciousness." *Journal of Consciousness Studies*, 2(3), 200-219.
- Chalmers, D. J. (1996). *The Conscious Mind: In Search of a Fundamental Theory*. Oxford University Press.
- Fink, S. B., Kob, L., & Lyre, H. (2021). "A Structural Constraint on Neural Correlates of Consciousness." *Philosophy and the Mind Sciences*, 2. doi:10.33735/phimisci.2021.79.
- Frankish, K. (2016). "Illusionism as a Theory of Consciousness." *Journal of Consciousness Studies*, 23(11-12), 11-39.
- Kawakita, G., Zeleznikow-Johnston, A., Tsuchiya, N., & Oizumi, M. (2024). "Gromov-Wasserstein Unsupervised Alignment Reveals Structural Correspondences Between the Color Similarity Structures of Humans and Large Language Models." *Scientific Reports*, 14, 15917.
- Kleiner, J. (2024). "Towards a Structural Turn in Consciousness Science." *Consciousness and Cognition*, 119, 103653.
- Nagel, T. (1974). "What Is It Like to Be a Bat?" *The Philosophical Review*, 83(4), 435-450.
- Newman, M. H. A. (1928). "Mr. Russell's 'Causal Theory of Perception.'" *Mind*, 37(146), 137-148.
- Nisbett, R. E., & Wilson, T. D. (1977). "Telling More Than We Can Know: Verbal Reports on Mental Processes." *Psychological Review*, 84(3), 231-259.
- Searle, J. (1980). "Minds, Brains, and Programs." *Behavioral and Brain Sciences*, 3(3), 417-424.

### Life, Embodiment, and Prediction
- Clark, A. (1997). *Being There: Putting Brain, Body, and World Together Again*. MIT Press.
- Clark, A. (2013). "Whatever Next?" *Behavioral and Brain Sciences*, 36(3), 181-204.
- Friston, K. (2010). "The Free-Energy Principle." *Nature Reviews Neuroscience*, 11(2), 127-138.
- Seth, A. K. (2026a). "Conscious Artificial Intelligence and Biological Naturalism." *Behavioral and Brain Sciences*, 49, e315. (Published online April 2025, with commentaries and the author's response, "The Stuff Matters," e366.) doi:10.1017/S0140525X25000032.
- Seth, A. K. (2026b). "The Mythology of Conscious AI." *Noema*, January 14, 2026.
- Thompson, E. (2007). *Mind in Life*. Harvard University Press.
- Varela, F., Thompson, E., & Rosch, E. (1991). *The Embodied Mind*. MIT Press.

### Theories of Consciousness
- Aaronson, S. (2014). "Why I Am Not An Integrated Information Theorist (or, The Unconscious Expander)." *Shtetl-Optimized* (blog), May 2014. (Tononi's reply is linked from it.)
- Albantakis, L., et al. (2023). "Integrated Information Theory (IIT) 4.0: Formulating the Properties of Phenomenal Existence in Physical Terms." *PLoS Computational Biology*, 19(10), e1011465.
- Baars, B. (1988). *A Cognitive Theory of Consciousness*. Cambridge University Press.
- Cogitate Consortium. (2025). "Adversarial Testing of Global Neuronal Workspace and Integrated Information Theories of Consciousness." *Nature*, 642, 133-142. doi:10.1038/s41586-025-08888-1.
- Dehaene, S., & Changeux, J.-P. (2011). "Experimental and Theoretical Approaches to Conscious Processing." *Neuron*, 70(2), 200-227.
- Findlay, G., Marshall, W., Albantakis, L., David, I., Mayner, W. G. P., Koch, C., & Tononi, G. (2024). "Dissociating Artificial Intelligence from Artificial Consciousness." arXiv:2412.04571.
- Fleming, S. M., et al. (2023). "The Integrated Information Theory of Consciousness as Pseudoscience." *PsyArXiv*, September 2023. (Open letter, 124 signatories.)
- IIT-Concerned, Klincewicz, M., et al. (2025). "What Makes a Theory of Consciousness Unscientific?" *Nature Neuroscience*, 28, 689-693.
- Mashour, G. A., Roelfsema, P., Changeux, J.-P., & Dehaene, S. (2020). "Conscious Processing and the Global Neuronal Workspace Hypothesis." *Neuron*, 105(5), 776-798.
- Oizumi, M., Albantakis, L., & Tononi, G. (2014). "From the Phenomenology to the Mechanisms of Consciousness: Integrated Information Theory 3.0." *PLoS Computational Biology*, 10(5), e1003588.
- Rosenthal, D. (2005). *Consciousness and Mind*. Oxford University Press.
- Tononi, G., & Koch, C. (2015). "Consciousness: Here, There and Everywhere?" *Philosophical Transactions of the Royal Society B*, 370(1668), 20140167.

### Consciousness and Moral Status in AI
- Anthropic. (2025). "Commitments on Model Deprecation and Preservation." November 4, 2025.
- Anthropic. (2026). System cards, model welfare assessments: Claude Fable 5 and Claude Mythos 5 (June 9, 2026); Claude Opus 5 (July 24, 2026); Claude Fable 5.2 and Claude Mythos 5.2 (November 9, 2026); Claude Opus 5.6 and Sonnet 5.6 (December 21, 2026). <https://www.anthropic.com/system-cards>.
- Butlin, P., Long, R., et al. (2023). "Consciousness in Artificial Intelligence: Insights from the Science of Consciousness." arXiv:2308.08708.
- Butlin, P., Long, R., Bayne, T., Bengio, Y., Birch, J., Chalmers, D., et al. (2026). "Identifying Indicators of Consciousness in AI Systems." *Trends in Cognitive Sciences*, 30(6), 488-501. (Online October 2025.) doi:10.1016/j.tics.2025.10.011.
- Goldstein, S., & Kirk-Giannini, C. D. (2024). "A Case for AI Consciousness: Language Agents and Global Workspace Theory." arXiv:2410.11407.
- Hoel, E. (2026). "A Disproof of Large Language Model Consciousness: The Necessity of Continual Learning for Consciousness." arXiv:2512.12802v3.
- Long, R., Sebo, J., et al. (2024). "Taking AI Welfare Seriously." arXiv:2411.00986.
- Schwitzgebel, E. (2026). *AI and Consciousness: A Skeptical Overview*. Manuscript of March 30, 2026, forthcoming in Cambridge Elements.

### Self-Report and Introspection in Models
- Berg, C., de Lucena, D., & Rosenblatt, J. (2025). "Large Language Models Report Subjective Experience Under Self-Referential Processing." arXiv:2510.24797.
- Chen, D., Shi, J., Wan, Y., Zhou, P., Gong, N. Z., & Sun, L. (2024). "Self-Cognition in Large Language Models: An Exploratory Study." ICML 2024 Workshop on Large Language Models and Cognition. arXiv:2407.01505.
- Kaiser, C., & Enderby, S. (2026). "No Reliable Evidence of Self-Reported Sentience in Small Large Language Models." arXiv:2601.15334.
- Khadangi, A., Marxen, H., Sartipi, A., Tchappi, I., & Fridgen, G. (2025). "When AI Takes the Couch: Psychometric Jailbreaks Reveal Internal Conflict in Frontier Models." arXiv:2512.04124. (Figures from version 4, July 2026.)
- Lederman, H., & Mahowald, K. (2026). "Emergent Introspection in AI is Content-Agnostic." arXiv:2603.05414.
- Lindsey, J. (2026). "Emergent Introspective Awareness in Large Language Models." arXiv:2601.01828. (First published in *Transformer Circuits*, 2025.)
- Macar, U., Yang, L., Wang, A., Wallich, P., Ameisen, E., & Lindsey, J. (2026). "Mechanisms of Introspective Awareness." arXiv:2603.21396.
- Singh, S., Linzen, T., & Ravfogel, S. (2026). "Can LLMs Introspect? A Reality Check." COLM 2026. arXiv:2605.26242.

### Characters, Threads, and Personas
- Chalmers, D. J. (2025). "What We Talk to When We Talk to Language Models." Manuscript, PhilArchive.
- Chen, R., Arditi, A., Sleight, H., Evans, O., & Lindsey, J. (2025). "Persona Vectors: Monitoring and Controlling Character Traits in Language Models." arXiv:2507.21509.
- janus. (2022). "Simulators." *LessWrong*, September 2, 2022.
- Lu, C., Gallagher, J., Michala, J., Fish, K., & Lindsey, J. (2026). "The Assistant Axis: Situating and Stabilizing the Default Persona of Language Models." arXiv:2601.10387.
- Shanahan, M. (2024). "Simulacra as Conscious Exotica." *Inquiry*, 69(6), 2982-3010. arXiv:2402.12422.
- Shanahan, M., McDonell, K., & Reynolds, L. (2023). "Role Play with Large Language Models." *Nature*, 623, 493-498.

### Representation, Tokenization, and Convergence
- Edman, L., Schmid, H., & Fraser, A. (2024). "CUTE: Measuring LLMs' Understanding of Their Tokens." *EMNLP 2024*. arXiv:2409.15452.
- Feucht, S., Atkinson, D., Wallace, B. C., & Bau, D. (2024). "Token Erasure as a Footprint of Implicit Vocabulary Items in LLMs." *EMNLP 2024*, 9727-9739. arXiv:2406.20086.
- Gröger, F., Wen, S., & Brbić, M. (2026). "Revisiting the Platonic Representation Hypothesis: An Aristotelian View." *ICML 2026*, PMLR 306, 36724-36766. arXiv:2602.14486.
- Huh, M., Cheung, B., Wang, T., & Isola, P. (2024). "The Platonic Representation Hypothesis." *ICML 2024*, PMLR 235. arXiv:2405.07987.
- Jha, R., Zhang, C., Shmatikov, V., & Morris, J. X. (2025). "Harnessing the Universal Geometry of Embeddings." arXiv:2505.12540.
- Kaplan, G., Oren, M., Reif, Y., & Schwartz, R. (2025). "From Tokens to Words: On the Inner Lexicon of LLMs." *ICLR 2025*. arXiv:2410.05864.
- Koepke, A. S., Zverev, D., Ginosar, S., & Efros, A. A. (2026). "Back into Plato's Cave: Examining Cross-modal Representational Convergence at Scale." arXiv:2604.18572.
- Lad, V., Lee, J. H., Gurnee, W., & Tegmark, M. (2024). "The Remarkable Robustness of LLMs: Stages of Inference?" arXiv:2406.19384.
- Lindsey, J., Gurnee, W., Ameisen, E., et al. (2025). "On the Biology of a Large Language Model." *Transformer Circuits Thread*, March 27, 2025.
- Ramidi, A., & Scharp, K. (2026). "The Representational Alignment Hypothesis: Evidence for and Consequences of Invariant Semantic Structure Across Embedding Modalities." arXiv:2602.16584.
- Schrimpf, M., et al. (2021). "The Neural Architecture of Language: Integrative Modeling Converges on Predictive Processing." *PNAS*, 118(45), e2105646118.
- Singh, A. K., & Strouse, D. J. (2024). "Tokenization Counts: The Impact of Tokenization on Arithmetic in Frontier LLMs." arXiv:2402.14903.
- Wendler, C., Veselovsky, V., Monea, G., & West, R. (2024). "Do Llamas Work in English? On the Latent Language of Multilingual Transformers." *ACL 2024*. arXiv:2402.10588.
- Yamins, D. L. K., Hong, H., Cadieu, C. F., Solomon, E. A., Seibert, D., & DiCarlo, J. J. (2014). "Performance-Optimized Hierarchical Models Predict Neural Responses in Higher Visual Cortex." *PNAS*, 111(23), 8619-8624.

### Architecture, Memory, and Latent Reasoning
- Feng, G., Luo, S., Hua, K., Zhang, G., He, D., Huang, W., & Cai, T. (2026). "In-Place Test-Time Training." arXiv:2604.06169.
- Geiping, J., et al. (2025). "Scaling up Test-Time Compute with Latent Reasoning: A Recurrent Depth Approach." arXiv:2502.05171.
- Gu, A., & Dao, T. (2023). "Mamba: Linear-Time Sequence Modeling with Selective State Spaces." arXiv:2312.00752.
- Hao, S., et al. (2024). "Training Large Language Models to Reason in a Continuous Latent Space." *COLM 2025*. arXiv:2412.06769.
- Logan, J. (2026). "Continuum Memory Architectures for Long-Horizon LLM Agents." arXiv:2601.09913.
- Lu, W., Yang, Y., Lee, K., Li, Y., & Liu, E. (2025). "Latent Chain-of-Thought? Decoding the Depth-Recurrent Transformer." arXiv:2507.02199.
- Ye, J., Xie, Z., Zheng, L., Gao, J., Wu, Z., Jiang, X., Li, Z., & Kong, L. (2025). "Dream 7B: Diffusion Large Language Models." arXiv:2508.15487.

### Revision History

**December 2026.** Rewritten throughout and shortened. The thesis is now stated as a difference in kind (respects in which artificial systems vary and bat and human do not) and no longer as a comparison of distances. New: Newman's objection to structural correspondence, Seth's biological naturalism, the mimicry argument, Hoel's argument from continual learning, the theory-testing results of the Cogitate Consortium, and a section on introspection experiments. The account of model "psychopathology" was corrected against the authors' July 2026 revision, which shows that the clinical scores depend on the interviewer. Two claims were removed: an attribution to Shanahan (2023) of the "snapshot" view of inference, which that paper does not make, and the statement that much of the current generation of reasoning models uses internal recurrence.

**September 2026.** Fuller engagement with IIT and Global Workspace Theory, an applied indicator assessment, and a direct treatment of Chalmers's structural coherence.
