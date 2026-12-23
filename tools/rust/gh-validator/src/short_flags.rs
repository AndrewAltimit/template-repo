//! Short flags of every `gh` command, from `gh help reference` (gh 2.108).
//!
//! One line per command; `b=body` takes a value, `w:web` does not. The long
//! name decides what the value means, see [`crate::args`]. A command or flag
//! that is missing here is read with the cautious generic rules, so a newer
//! gh is at worst refused too often. To update: run `gh help reference` and
//! copy the `-x, --name` lines of the commands that changed.

/// Short flag `c` of `command` (such as `pr comment`): its long name and
/// whether it takes a value.
pub fn lookup(command: &str, c: char) -> Option<(&'static str, bool)> {
    let (_, flags) = SHORT_FLAGS.iter().find(|(name, _)| *name == command)?;
    flags.split(' ').find_map(|flag| {
        let rest = flag.strip_prefix(c)?;
        match rest.strip_prefix('=') {
            Some(long) => Some((long, true)),
            None => rest.strip_prefix(':').map(|long| (long, false)),
        }
    })
}

/// The command that `words` (the non-flag arguments) start with, and how
/// many words name it.
pub fn command(words: &[&str]) -> Option<(&'static str, usize)> {
    let name = |i: usize, word: &str| {
        let canonical = match (i, word) {
            (0, "agent" | "agents" | "agent-tasks") => "agent-task",
            (0, "at") => "attestation",
            (0, "cs") => "codespace",
            (0, "ext" | "extensions") => "extension",
            (0, "rs") => "ruleset",
            (0, "skills") => "skill",
            (0, _) => word,
            (_, "ls") => "list",
            (_, "new") => "create",
            _ if words[0] == "pr" && word == "co" => "checkout",
            _ if matches!(words[0], "secret" | "variable") && word == "remove" => "delete",
            _ => word,
        };
        canonical.to_string()
    };
    (1..=words.len().min(3)).rev().find_map(|n| {
        let path: Vec<String> = words[..n]
            .iter()
            .enumerate()
            .map(|(i, word)| name(i, word))
            .collect();
        let path = path.join(" ");
        SHORT_FLAGS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(name, _)| (*name, n))
    })
}

#[rustfmt::skip]
const SHORT_FLAGS: &[(&str, &str)] = &[
    ("agent-task create", "b=base a=custom-agent F=from-file"),
    ("agent-task list", "q=jq L=limit t=template w:web"),
    ("agent-task view", "q=jq t=template w:web"),
    ("alias set", "s:shell"),
    ("api", "F=field H=header i:include q=jq X=method p=preview f=raw-field t=template"),
    ("attestation download", "d=digest-alg L=limit o=owner R=repo"),
    ("attestation verify", "b=bundle i=cert-identity-regex d=digest-alg q=jq L=limit o=owner R=repo t=template"),
    ("auth login", "c:clipboard p=git-protocol h=hostname s=scopes w:web"),
    ("auth logout", "h=hostname u=user"),
    ("auth refresh", "c:clipboard h=hostname r=remove-scopes s=scopes"),
    ("auth setup-git", "f:force h=hostname"),
    ("auth status", "a:active h=hostname t:show-token"),
    ("auth switch", "h=hostname u=user"),
    ("auth token", "h=hostname u=user"),
    ("browse", "a:actions b=branch c:commit n:no-browser p:projects r:releases s:settings w:wiki"),
    ("cache delete", "a:all r=ref"),
    ("cache list", "q=jq k=key L=limit O=order r=ref S=sort t=template"),
    ("codespace code", "c=codespace R=repo w:web"),
    ("codespace cp", "c=codespace e:expand p=profile r:recursive R=repo"),
    ("codespace create", "b=branch d=display-name l=location m=machine R=repo s:status w:web"),
    ("codespace delete", "c=codespace f:force o=org R=repo u=user"),
    ("codespace edit", "c=codespace d=display-name m=machine R=repo"),
    ("codespace jupyter", "c=codespace R=repo"),
    ("codespace list", "q=jq L=limit o=org R=repo t=template u=user w:web"),
    ("codespace logs", "c=codespace f:follow R=repo"),
    ("codespace ports", "c=codespace q=jq R=repo t=template"),
    ("codespace rebuild", "c=codespace R=repo"),
    ("codespace ssh", "c=codespace d:debug R=repo"),
    ("codespace stop", "c=codespace o=org R=repo u=user"),
    ("codespace view", "c=codespace q=jq R=repo t=template"),
    ("completion", "s=shell"),
    ("config get", "h=host"),
    ("config list", "h=host"),
    ("config set", "h=host"),
    ("discussion comment", "b=body F=body-file"),
    ("discussion create", "b=body F=body-file c=category l=label t=title"),
    ("discussion edit", "b=body F=body-file c=category t=title"),
    ("discussion list", "A=author c=category q=jq l=label L=limit S=search s=state t=template w:web"),
    ("discussion view", "c:comments q=jq L=limit t=template w:web"),
    ("event listen", "q=jq t=template"),
    ("event subscription create", "q=jq t=template"),
    ("event subscription list", "q=jq L=limit t=template"),
    ("event subscription view", "q=jq t=template"),
    ("extension browse", "s:single-column"),
    ("extension search", "q=jq L=limit t=template w:web"),
    ("gist create", "d=desc f=filename p:public w:web"),
    ("gist edit", "a=add d=desc f=filename r=remove"),
    ("gist list", "L=limit"),
    ("gist view", "f=filename r:raw w:web"),
    ("gpg-key add", "t=title"),
    ("gpg-key delete", "y:yes"),
    ("issue artifact create", "b=body F=body-file"),
    ("issue artifact download", "D=dir O=output"),
    ("issue artifact edit", "b=body F=body-file"),
    ("issue artifact list", "q=jq L=limit t=template"),
    ("issue artifact view", "q=jq t=template w:web"),
    ("issue close", "c=comment r=reason"),
    ("issue comment", "b=body F=body-file e:editor w:web"),
    ("issue create", "a=assignee b=body F=body-file e:editor l=label m=milestone p=project T=template t=title w:web"),
    ("issue develop", "b=base c:checkout l:list n=name"),
    ("issue edit", "b=body F=body-file m=milestone t=title"),
    ("issue list", "a=assignee A=author q=jq l=label L=limit m=milestone S=search s=state t=template w:web"),
    ("issue lock", "r=reason"),
    ("issue reopen", "c=comment"),
    ("issue status", "q=jq t=template"),
    ("issue view", "c:comments q=jq t=template w:web"),
    ("label clone", "f:force"),
    ("label create", "c=color d=description f:force"),
    ("label edit", "c=color d=description n=name"),
    ("label list", "q=jq L=limit S=search t=template w:web"),
    ("org list", "L=limit"),
    ("pr", "R=repo"),
    ("pr checkout", "b=branch f:force"),
    ("pr checks", "i=interval q=jq t=template w:web"),
    ("pr close", "c=comment d:delete-branch"),
    ("pr comment", "b=body F=body-file e:editor w:web"),
    ("pr create", "a=assignee B=base b=body F=body-file d:draft e:editor f:fill H=head l=label m=milestone p=project r=reviewer T=template t=title w:web"),
    ("pr diff", "e=exclude w:web"),
    ("pr edit", "B=base b=body F=body-file m=milestone t=title"),
    ("pr list", "a=assignee A=author B=base d:draft H=head q=jq l=label L=limit S=search s=state t=template w:web"),
    ("pr lock", "r=reason"),
    ("pr merge", "A=author-email b=body F=body-file d:delete-branch m:merge r:rebase s:squash t=subject"),
    ("pr reopen", "c=comment"),
    ("pr revert", "b=body F=body-file d:draft t=title"),
    ("pr review", "a:approve b=body F=body-file c:comment r:request-changes"),
    ("pr status", "c:conflict-status q=jq t=template"),
    ("pr view", "c:comments q=jq t=template w:web"),
    ("project close", "q=jq t=template"),
    ("project copy", "q=jq t=template"),
    ("project create", "q=jq t=template"),
    ("project delete", "q=jq t=template"),
    ("project edit", "d=description q=jq t=template"),
    ("project field-create", "q=jq t=template"),
    ("project field-delete", "q=jq t=template"),
    ("project field-list", "q=jq L=limit t=template"),
    ("project item-add", "q=jq t=template"),
    ("project item-archive", "q=jq t=template"),
    ("project item-create", "q=jq t=template"),
    ("project item-delete", "q=jq t=template"),
    ("project item-edit", "q=jq t=template"),
    ("project item-list", "q=jq L=limit t=template"),
    ("project link", "R=repo T=team"),
    ("project list", "q=jq L=limit t=template w:web"),
    ("project mark-template", "q=jq t=template"),
    ("project unlink", "R=repo T=team"),
    ("project view", "q=jq t=template w:web"),
    ("release create", "d:draft n=notes F=notes-file p:prerelease t=title"),
    ("release delete", "y:yes"),
    ("release delete-asset", "y:yes"),
    ("release download", "A=archive D=dir O=output p=pattern"),
    ("release edit", "n=notes F=notes-file t=title"),
    ("release list", "q=jq L=limit O=order t=template"),
    ("release verify", "q=jq t=template"),
    ("release verify-asset", "q=jq t=template"),
    ("release view", "q=jq t=template w:web"),
    ("repo archive", "y:yes"),
    ("repo autolink create", "n:numeric"),
    ("repo autolink list", "q=jq t=template w:web"),
    ("repo autolink view", "q=jq t=template"),
    ("repo clone", "u=upstream-remote-name"),
    ("repo create", "c:clone d=description g=gitignore h=homepage l=license r=remote s=source t=team p=template"),
    ("repo deploy-key add", "w:allow-write t=title"),
    ("repo deploy-key list", "q=jq t=template"),
    ("repo edit", "d=description h=homepage"),
    ("repo license view", "w:web"),
    ("repo list", "q=jq l=language L=limit t=template"),
    ("repo read-dir", "q=jq t=template"),
    ("repo read-file", "q=jq o=output t=template"),
    ("repo rename", "y:yes"),
    ("repo set-default", "u:unset v:view"),
    ("repo sync", "b=branch s=source"),
    ("repo unarchive", "y:yes"),
    ("repo view", "b=branch q=jq t=template w:web"),
    ("ruleset check", "w:web"),
    ("ruleset list", "L=limit o=org p:parents w:web"),
    ("ruleset view", "o=org p:parents w:web"),
    ("run download", "D=dir n=name p=pattern"),
    ("run list", "a:all b=branch c=commit e=event q=jq L=limit s=status t=template u=user w=workflow"),
    ("run rerun", "d:debug j=job"),
    ("run view", "a=attempt j=job q=jq t=template v:verbose w:web"),
    ("run watch", "i=interval"),
    ("search code", "q=jq L=limit R=repo t=template w:web"),
    ("search commits", "q=jq L=limit R=repo t=template w:web"),
    ("search issues", "q=jq L=limit R=repo t=template w:web"),
    ("search prs", "B=base H=head q=jq L=limit R=repo t=template w:web"),
    ("search repos", "q=jq L=limit t=template w:web"),
    ("secret delete", "a=app e=env o=org u:user"),
    ("secret list", "a=app e=env q=jq o=org t=template u:user"),
    ("secret set", "a=app b=body e=env f=env-file o=org r=repos u:user v=visibility"),
    ("skill install", "f:force"),
    ("skill list", "q=jq t=template"),
    ("skill search", "q=jq L=limit t=template"),
    ("ssh-key add", "t=title"),
    ("ssh-key delete", "y:yes"),
    ("status", "e=exclude o=org"),
    ("variable delete", "e=env o=org"),
    ("variable get", "e=env q=jq o=org t=template"),
    ("variable list", "e=env q=jq o=org t=template"),
    ("variable set", "b=body e=env f=env-file o=org r=repos v=visibility"),
    ("workflow list", "a:all q=jq L=limit t=template"),
    ("workflow run", "F=field f=raw-field r=ref"),
    ("workflow view", "r=ref w:web y:yaml"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_well_formed() {
        for (name, flags) in SHORT_FLAGS {
            for flag in flags.split(' ') {
                let c = flag.chars().next().unwrap();
                let (long, _) = lookup(name, c).unwrap_or_else(|| panic!("{name}: {flag}"));
                assert!(
                    flag.len() == long.len() + 2 && long.len() > 1,
                    "{name}: {flag}"
                );
            }
        }
    }

    #[test]
    fn commands_and_aliases() {
        assert_eq!(command(&["pr", "new", "x"]), Some(("pr create", 2)));
        assert_eq!(command(&["cs", "ls"]), Some(("codespace list", 2)));
        assert_eq!(
            command(&["repo", "deploy-key", "add", "k.pub"]),
            Some(("repo deploy-key add", 3))
        );
        assert_eq!(command(&["nope"]), None);
        assert_eq!(lookup("run list", 'b'), Some(("branch", true)));
        assert_eq!(lookup("pr create", 'w'), Some(("web", false)));
        assert_eq!(lookup("run list", 'n'), None);
    }
}
