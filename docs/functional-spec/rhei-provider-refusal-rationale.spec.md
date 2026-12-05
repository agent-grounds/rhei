# FS-rhei-provider-refusal-rationale: Why Provider Refusal Recognition Is Closed

This explanation accompanies the recognition contract in [§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals).
The contract owns the accepted grammars, provider set, and event decoding.

**The provider set is closed**: `openai` and `anthropic` are the whole of it,
and a provider joins it by a change to the specification rather than to a
project's configuration. The set is what carries the claim being made — that
this line names a reset instant worth sleeping on. A registry id cannot carry
that claim, because an entry may be named anything and wrap anything
([§FS-rhei-agents.2.1](rhei-agents.spec.md#21-custom-agents)); an entry named `cld1` resolving `anthropic` is therefore
recognized, and one named `codex` resolving `acme` is not.

**The time-of-day grammar's period vocabulary is closed on the same terms**,
and so is each word's maximum. `session` and `weekly` are the whole of that
vocabulary, and a third period word, or another maximum, joins it by a change
to the specification rather than by a project's configuration — the rule the
provider set is already held to. An open token slot would rest recognition on
the provider set and a sentence shape alone, so a recognized provider printing
`You've hit your disk limit · resets 6am (Europe/Zurich)` would park. Unknown
period words stay ordinary process results, and neither grammar is
configurable through project settings.

**A dated reset names one instant because its year is bounded.** Claude prints
a reset more than a day out with a date and no year, as in `resets Dec 1, 1pm
(Europe/Zurich)`. Rhei infers the year only within the period's own length —
5 hours for `session` and 7 days for `weekly`, the length of the window each
word names — and no span that short holds the same month and day twice, so the
line names at most one instant ([§FS-rhei-run.3.3](rhei-run.spec.md#33-provider-limit-parking)). A dated line with no instant
within that bound contradicts its own period and stays an ordinary process
result: `You've hit your session limit · resets Oct 1, 5:59am (Europe/Zurich)`
printed two weeks before Oct 1, or a Feb 29 with no leap day in reach. A line
that prints no date needs no bound, because it is resolved on the observation's
date or the next. The Codex grammar in [§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals) prints its year,
so it needs no inference at all.

Two cases stay ordinary process results whatever the invocation printed. A
resolved provider **outside the set**, including one differing only in case: a
profile written `"provider": "Anthropic"` does not park. And a state that
resolves an agent but **no provider at all** — a bare `agent:` with no model
profile and no `<provider>` in its target ([§FS-rhei-agents.1.4](rhei-agents.spec.md#14-resolution-order)). Recognition
keys on the resolved provider, so there is nothing to match, and the
invocation is routed as the agent failure it appears to be; a provider derived
from a `pi` model to key an outage wait is not a resolved provider here
([§FS-rhei-agents.2.3](rhei-agents.spec.md#23-recognized-provider-refusals)), so `pi:openai/gpt-5` is not recognized and
`pi:openai:gpt-5` is. Program states resolve no agent and never park.
