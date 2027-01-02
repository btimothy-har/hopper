#!/usr/bin/env bash
# Fails when something sits on the wrong side of a boundary. Each refusal says which. AGENTS.md says the main ones.
set -euo pipefail
cd "$(dirname "$0")/.."

failed=0

# refuse <message> <pattern> <pathspec>...
# Perl, because the git that comes with macOS may lack `git grep -P`, and a search that cannot run must not pass.
refuse() {
  local message=$1 pattern=$2 found
  shift 2
  found=$(git ls-files -coz --exclude-standard --deduplicate -- "$@" |
    PATTERN=$pattern xargs -0 perl -ne 'print "$ARGV:$.:$_" if /$ENV{PATTERN}/; close ARGV if eof')
  if [[ -n $found ]]; then
    printf '%s\n%s\n\n' "$message" "$found" >&2
    failed=1
  fi
}

# People may write about anything in these. A lock file is full of hashes, which can spell any short word. Prompts are Markdown too, and they get no such freedom.
prose=(':!web/pnpm-lock.yaml' ':!docs/' ':!references/' ':(exclude,glob)**/README.md' ':!AGENTS.md' ':!scripts/check-layout.sh')

# The binary links every engine, and so do a few of its examples and tests.
links_claude_code=(Cargo.lock crates/hopper/Cargo.toml crates/hopper/src/main.rs
  crates/hopper/tests/binary/questions.rs)
links_omp=("${links_claude_code[@]}" crates/hopper/examples)

refuse "Only agents/omp/ may name omp, its flags or its files:" \
  '(?<![A-Za-z])(omp|OMP|Omp)(?![a-z])|(?<=[a-z])Omp(?![a-z])|(?i:oh-my-pi)' \
  . ':!agents/omp/' ':!Cargo.toml' ':!.github/dependabot.yml' "${links_omp[@]/#/:!}" "${prose[@]}"
refuse "Only agents/claude-code/ may name Claude Code, its flags or its files:" '(?i)(?<![a-z])claude(?![a-z])' \
  . ':!agents/claude-code/' ':!Cargo.toml' ':!.github/dependabot.yml' "${links_claude_code[@]/#/:!}" "${prose[@]}"

# What links an engine may say the name of its crate, and nothing more.
refuse "This may name omp only as the crate hopper-omp:" \
  '(?<!hopper[-_])(?<![A-Za-z])(omp|OMP|Omp)(?![a-z])|(?<=[a-z])Omp(?![a-z])|hopper[-_]omp[-\w]|(?i:oh-my-pi)' \
  "${links_omp[@]}"
refuse "This may name Claude Code only as the crate hopper-claude-code:" \
  '(?i)(?<!hopper[-_])(?<![a-z])claude(?![a-z])|hopper[-_]claude(?![-_]code(?![-\w]))' "${links_claude_code[@]}"
# The workspace has to say where a crate is too.
refuse "Cargo.toml may name an engine only in the line that says where its crate is:" \
  '^(?!hopper-(omp|claude-code) = \{ path = "agents/\1/recipe" \}$).*(?i:(?<![a-z])omp(?![a-z])|oh-my-pi|claude)' \
  Cargo.toml
# Dependabot has to be told where each engine's pin is.
refuse ".github/dependabot.yml may name an engine only in the line that says where its pin is:" \
  '^(?! +- /agents/(omp|claude-code)/pinned$).*(?i:(?<![a-z])omp(?![a-z])|oh-my-pi|claude)' .github/dependabot.yml

refuse "Only crates/host/ may name Herdr:" '(?i)herdr' . ':!crates/host/' "${prose[@]}"

# refuse_in_tests <message> <pattern> <pathspec>...
# As refuse, but the pattern sees a file at once, so a name is found however its line is broken or what stands in front.
# Comments, imports that keep a name, and what `$ships` names are left out. A new file is read in full.
refuse_in_tests() {
  local message=$1 pattern=$2 found
  shift 2
  found=$(git ls-files -coz --exclude-standard --deduplicate -- "$@" |
    PATTERN=$pattern SHIPS="${ships[*]}" xargs -0 perl -0777 -ne '
      s{^(\s*)//.*}{$1}mg;
      my $from = 0;
      if (grep { $_ eq $ARGV } split / /, $ENV{SHIPS}) {
        # What ships ends where the first test begins. A module of tests in another file is no end.
        $from = /^\s*#\[(?:test\b|cfg\((?:\w+\()*test\b)(?!.*\]\s*(?:#.*\s*)*(?:pub(?:\(\w+\))? )?mod \w+;)/m ? $-[0] : length;
      }
      my $keeps = qr/(?:pub(?:\([\w ]+\))?\s+)?use\s(?:(?!\bas\b)[\w:{},*\s])*;/;
      $keeps = qr/import (?:type )?\{(?:\s*(?:type \w+|ChildProcess|spawn|execFile),?)+\s*\} from "node:child_process";/
        if $ARGV =~ /\.tsx?$/;
      s{^(\s*)($keeps)}{ $1 . $2 =~ s/[^\n]/ /gr }gme;
      while (/$ENV{PATTERN}/g) {
        my $at = $-[0];
        next if $at < $from;
        my $line = 1 + (substr($_, 0, $at) =~ tr/\n//);
        my ($text) = substr($_, $at) =~ /(.*)/;
        print "$ARGV:$line:$text\n";
      }')
  if [[ -n $found ]]; then
    printf '%s\n%s\n\n' "$message" "$found" >&2
    failed=1
  fi
}

# A test's programs could reach the server, the core and the login service of whoever runs it. So the names of what starts
# programs, and of those programs, are refused wherever they stand in a test, except in the uses that are written down here.
#
# This is a fence for a test that is written the plain way: a start by name, by path or through a shell. It reads text, and
# does not see a start that is hidden: in an alias of git, behind `env`, by a name that is put together from parts, or by a
# function of the product. What keeps a test apart is `Apart`, whose programs cannot lose their environment.
how="Tests start Hopper, the core and the system's services through Apart, Rig or Home (crates/host/rig/src/apart.rs)"
# What starts programs in the product. Only the tests in these files are looked at.
ships=(agents/claude-code/recipe/src/lib.rs agents/omp/recipe/src/lib.rs crates/hopper/src/install.rs
  crates/hopper/src/lib.rs crates/hopper/src/terminal.rs crates/host/src/below.rs crates/host/src/git/record.rs
  crates/host/src/hold.rs
  crates/host/src/run.rs crates/host/src/run/sending.rs crates/host/src/service.rs
  crates/host/src/terminals/attach.rs crates/host/src/terminals/mod.rs
  crates/host/src/terminals/wake.rs crates/host/src/terminals/window.rs crates/server/src/machine.rs)
rust=('crates/*.rs' 'agents/*.rs' ':!crates/host/rig/src/apart.rs' ':!crates/host/rig/src/built.rs'
  ':!crates/engine/fake/src/terminal.rs')

# Programs that know nothing of the server, the core or a service.
harmless='"(git|ps|lsof|id|kill|sleep|sh|/bin/sh)"'
# This test's own program, and the engine that a test of an engine looked up.
harmless+='|std::env::current_exe\(\)|program\(\)\.expect'
# The two programs that only hold an engine or a terminal's mode. Cargo is not here: only crates/host/rig/src/built.rs
# runs it, since a build takes programs away from the tests beside it.
harmless+='|env!\("CARGO_BIN_EXE_hopper-(hold|keys)"\)'
# The engines' own `Command` only says what would be started. The two calls are of a test's stand-in with this name.
says='\s*\{|, EngineError>|::new\((0, ""|code, stderr)\)'
refuse_in_tests "$how, and nothing else with Command:" \
  "\bCommand\b(?!\s*::\s*new\(\s*($harmless)|$says)|\b(posix_spawnp?|exec[vl][pe]*)\b" "${rust[@]}"

# Harmless programs, one that is on no machine, and the git tests' runner, which hands on what git code asks for.
runs='\.run\((\s*"(git|ps|cat|kill|/bin/sh|no-such-program-hopper)"|program, args, opts\))'
# Asking a login shell for its environment, and the git code of the tests in record.rs.
runs+='|(?<=environment\(&SystemRunner)|(?<=environment_within\(&SystemRunner)|,\s*random: &SystemRandom,'
refuse_in_tests "$how, and nothing else with SystemRunner:" "\bSystemRunner\b(?!$runs)" "${rust[@]}"

# A shell starts whatever its script says, with the environment that it has.
shells=(
  ':!crates/engine/fake/src/real.rs'     # plays a helper that outlives its engine
  ':!crates/host/rig/src/apart_tests.rs' # gives the keeper environments that `Apart` would refuse
  ':!crates/host/rig/src/killed.rs'      # ends its own process group
  ':!crates/host/src/run.rs'             # tests what runs programs
  ':!crates/host/tests/ends_with_us.rs'  # the same, for what ends with the server
  ':!crates/host/tests/killed_server.rs' # the same, when the server is killed
)
refuse_in_tests "Tests take a shell from Apart, as apart.command(\"/bin/sh\"), so that it has the test's environment:" \
  '\b(Command\s*::\s*new|SystemRunner\s*\.\s*run)\(\s*"(/bin/)?sh"' "${rust[@]}" "${shells[@]}"

# The binary's path is for `Home` alone. The other four programs are no server.
refuse_in_tests "$how, which know where the program is:" 'CARGO_BIN(?!_EXE_hopper-(hold|record|keys|fake-engine)")' \
  "${rust[@]}" ':!crates/hopper/tests/binary/machine.rs'

# Words about the core, and paths below a folder of its name.
named='(?!/| is not installed|: No such file)(?<!there is no herdr-core)(?<!-u GIT_TERMINAL_PROMPT herdr-core)'
# The helpers' own calls: `command` of `Apart` and `Rig`, `system` of `Home`, and the core that the keeper is given.
for each in launchctl systemctl herdr-core; do named+="(?<!command\\(\"$each)(?<!system\\(\"$each)"; done
named+='(?<!"keeper", "herdr-core)'
# A stand-in's file has the core's name.
core='(?<!join\()(?<!join\(hopper_host::terminals::)\bCORE_PROGRAM\b'
refuse_in_tests "$how, and name these programs nowhere else:" \
  "\b(launchctl|systemctl|herdr-core)\b$named|$core" "${rust[@]}"
refuse_in_tests "$how, and not from a script or by its path:" \
  '"-c",\s*r?#*"[^"]*\bhopper\b|target/(debug|release)[^"\n]*hopper' "${rust[@]}"

# The one call is of the engines' contract, which runs an engine in the test's own folder.
engine='\(&command, &self\.folder\.join\("work"\), self\.env\.clone\(\)\)'
refuse_in_tests "Only the helpers run Hopper in a terminal (crates/host/rig/src/by_hand.rs):" \
  "\bTerminal(\s+as\b|\s*;|\s*>?\s*::\s*run\b(?!$engine))" "${rust[@]}" ':!crates/host/rig/src/by_hand.rs'

ships=('')
# git and ps know nothing of Hopper, and node runs Playwright on a file of the tests.
harmless='"(git|ps)"|process\.execPath'
# `/…/.exec(` is a regular expression's, and the script that starts the keeper has an `exec /bin/sh`.
starts="\b(spawn|execFile)\b(?!\)?\(\s*($harmless))|\b(spawnSync|execSync|execFileSync|fork)\b"
starts+='|(?<!/\.)\bexec\b(?! /bin/sh )|\b(child_process|getBuiltinModule|Bun|launchctl|systemctl)\b'
refuse_in_tests "Tests start Hopper, the core and the system's services through Apart (web/tests/real/apart.ts):" "$starts" \
  'web/tests/*.ts' 'web/tests/*.tsx' 'web/*.config.ts' 'web/src/*.test.*' ':!web/tests/real/apart.ts'

refuse "Only crates/store/ may use SQLite:" '(?i)rusqlite|libsqlite' \
  . ':!crates/store/' ':!Cargo.toml' ':!Cargo.lock' "${prose[@]}"

# depends <crate> <allowed>: every direct or indirect workspace dependency of a crate, against the allowed list.
depends() {
  local crate=$1 allowed=" $2 " name
  while read -r name; do
    if [[ $allowed != *" $name "* ]]; then
      printf '%s may not depend on %s\n\n' "$crate" "$name" >&2
      failed=1
    fi
  done < <(cargo tree --locked -p "$crate" -e normal --prefix none --format '{p}' --all-features |
    awk '{print $1}' | grep '^hopper-' | sort -u | grep -vx "$crate" || true)
}

depends hopper-domain ""
depends hopper-protocol "hopper-domain"
depends hopper-host "hopper-domain"
depends hopper-store "hopper-domain hopper-protocol"
depends hopper-engine "hopper-domain hopper-protocol"
depends hopper-server "hopper-domain hopper-engine hopper-host hopper-protocol hopper-store"
# No engine links another.
for engine in hopper-claude-code hopper-omp; do
  depends "$engine" "hopper-domain hopper-engine hopper-host hopper-protocol"
done
# The fake engine never ships.
depends hopper "hopper-claude-code hopper-domain hopper-engine hopper-host hopper-omp hopper-protocol hopper-server \
hopper-store"

extra=$(cargo tree --locked -p hopper-domain -e normal --prefix none | tail -n +2)
if [[ -n $extra ]]; then
  printf 'hopper-domain must build with no dependency at all:\n%s\n\n' "$extra" >&2
  failed=1
fi

if ((failed)); then exit 1; fi
echo "layout: ok"
