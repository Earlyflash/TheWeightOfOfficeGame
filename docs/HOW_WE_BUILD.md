# How we build the game

Every feature and fix in The Weight of Office starts as a public issue and
takes the same route to players. AI agents do most of the building. Paul, the game's one
developer, decides what goes in.

![The route, drawn as nine rooms in a parliament building. 1, an idea is written up as a public GitHub issue. 2, it joins the queue, where the highest priority goes first. 3, one AI agent builds one idea. 4, every check must pass. 5, finished work collects in a branch called next. 6, only Paul merges next into main. 7, the issue closes, before the release. 8, new work ships every Tuesday. 9, what players tell us starts new ideas.](images/how-we-build/route.png)

## The route, step by step

1. **An idea.** Ideas come from Paul, from playing the game, from its test
   results and from players. Each is a
   [GitHub issue](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues)
   that says why it matters, what to change and how we'll know it's done.
2. **The queue.** Each idea has a priority. The next one built is the
   highest-priority idea that isn't waiting for another idea or overlapping
   with something already being built.
3. **A build.** Several AI agents, which we call the fleet, take ideas from the
   queue, often overnight. An agent claims one idea, says so on the issue and
   works on its own copy of the game. It then opens a pull request: a proposed
   change that anyone can read.
4. **The checks.** Automatic checks test the change on Windows and Linux. If
   any fail, it goes no further until it's fixed.
5. **Next.** A build that passes joins a shared branch called `next`, with no
   one needing to press a button. Its issue is marked *in test* and stays open.
6. **Paul decides.** When Paul is happy with what has collected in `next`, he
   merges it into `main`, the official version of the game. Only he does this.
7. **The issue closes.** This happens as soon as the work reaches `main`,
   which is before the release.
8. **The release.** Every Tuesday, if Paul has merged a batch since the last
   release, a new version is built for Windows and Linux. It has to start and
   run on clean machines before it's published.
9. **Players.** What people tell us about a release becomes new ideas, and the
   route starts again.

## What happens to an issue

![The five stages of an issue. 1, to do: waiting in the queue. 2, in progress: an agent has claimed it. 3, in review: built, and being checked. 4, in test: merged into next. 5, closed: reached main.](images/how-we-build/issue-life.png)

You can follow any idea on its issue page. A closed idea is finished and in
`main`, but it may be a few days before it's in a version you can download. The
[releases page](https://github.com/Earlyflash/TheWeightOfOfficeGame/releases)
lists what each version added.

If a build is abandoned, its issue goes back to the queue for another try.

## What the checks look for

![Four checks. Code: tidy code, and every test passes. Writing: each choice has reasons and someone against it. Balance: robot players try 3,000 games. Screens: everything fits, even in the largest text.](images/how-we-build/checks.png)

- **Code:** it's tidy, and every test passes.
- **Writing:** every effect of a choice has a reason, and at least one minister
  argues against every option.
- **Balance:** robot players play 3,000 games, which shows up choices that are
  too obviously the best one and changes that make the game too easy or too hard.
- **Screens:** every screen is opened at three sizes, and in the largest text,
  to make sure nothing is cut off.

A change that only touches documents skips the checks on the game.

## Why there are two branches

![A railway at dusk. Builds join a line called next by themselves, once checked, and collect there until Paul is happy with them. A signal box marked Paul controls the only track from next down to the line called main. Issues close when the batch reaches main. Further along main is the release station, every Tuesday.](images/how-we-build/two-branches.png)

`next` is where new work comes together, so agents can keep building without
waiting for Paul. `main` is the version we release from, and nothing gets there
without him. If he doesn't like something in `next`, it can be taken out before it
reaches `main`.

## Ideas from other people

![The route for an idea from someone else. 1, you write: anyone can open an issue. 2, Paul agrees: nothing is built until he does. 3, our version: we write our own and credit you. 4, same route: built and checked like the rest. 5, credited: we tell you, and close yours.](images/how-we-build/outside-ideas.png)

Anyone can [suggest an idea](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=idea.yml),
[share feedback](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=feedback.yml)
or [report a bug](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=bug_report.yml).
You can also [ask a question](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=question.yml).

- **Nothing is built from it automatically.** The agents only build issues
  opened from Paul's account. If Paul wants yours in the game, he adds the
  `accepted` label. Without it, your issue stays open as a suggestion.
- **We write our own issue from yours.** It names you and links to yours. The
  build follows our version, so the result may differ from what you suggested.
- **When it reaches `main`, we thank you on your issue and close it.** It's in
  the next release after that.

If you'd like to send code, please open an issue first. Paul reads every pull
request from outside, and none of them merge by themselves.
[Suggesting an idea](../CONTRIBUTING.md#suggesting-an-idea) has the details.

## If you want the detail

- [CONTRIBUTING.md](../CONTRIBUTING.md): branches, commits and pull requests
- [CLAUDE.md](../CLAUDE.md): the instructions the agents follow
- [ideas/README.md](../ideas/README.md): how the next idea is chosen
- [RELEASING.md](../RELEASING.md): how a release is made
- [AUTOMATION.md](AUTOMATION.md): the scripts and scheduled jobs behind all this

The pictures are drawn by [`scripts/flow-art.py`](../scripts/flow-art.py). If the
route changes, update the script, this page and the pictures' descriptions
together.
