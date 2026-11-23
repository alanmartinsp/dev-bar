//! URL da página web de um repositório a partir do remoto `origin` (T27).

/// Converte a URL do remoto na página do repo no navegador.
///
/// - `git@github.com:org/repo.git` → `https://github.com/org/repo`
/// - `git@ssh.dev.azure.com:v3/org/proj/repo` → `https://dev.azure.com/org/proj/_git/repo`
/// - `https://org@dev.azure.com/org/proj/_git/repo` → sem o usuário
/// - Remotos locais (caminhos de pasta) não têm página: `None`.
pub fn web_url(remote: &str) -> Option<String> {
    let remote = remote.trim();

    // Azure DevOps por SSH.
    if let Some(rest) = remote
        .strip_prefix("git@ssh.dev.azure.com:v3/")
        .or_else(|| remote.strip_prefix("ssh://git@ssh.dev.azure.com/v3/"))
    {
        let mut parts = rest.trim_end_matches('/').splitn(3, '/');
        let (org, project, repo) = (parts.next()?, parts.next()?, parts.next()?);
        return Some(format!("https://dev.azure.com/{org}/{project}/_git/{repo}"));
    }

    let (host, path) = if let Some(rest) = remote
        .strip_prefix("https://")
        .or_else(|| remote.strip_prefix("http://"))
    {
        let (authority, path) = rest.split_once('/')?;
        // Remove usuário e senha (`org@dev.azure.com`, `user:token@github.com`).
        let host = authority.rsplit('@').next()?;
        (host.to_string(), path.to_string())
    } else if let Some(rest) = remote.strip_prefix("ssh://") {
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit('@').next()?;
        // Porta SSH não faz parte da URL web.
        let host = host.split(':').next()?;
        (host.to_string(), path.to_string())
    } else if let Some((user_host, path)) = remote.split_once(':') {
        // Sintaxe scp: `git@github.com:org/repo.git`. Exclui caminhos do
        // Windows como `C:\repos\x` (uma letra antes do `:`).
        if !user_host.contains('@') || user_host.len() < 3 {
            return None;
        }
        let host = user_host.rsplit('@').next()?;
        (host.to_string(), path.to_string())
    } else {
        return None;
    };

    if host.is_empty() || !host.contains('.') {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    if path.is_empty() {
        return None;
    }
    Some(format!("https://{host}/{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github() {
        let expected = Some("https://github.com/empresa/crm-api".to_string());
        assert_eq!(web_url("git@github.com:empresa/crm-api.git"), expected);
        assert_eq!(web_url("https://github.com/empresa/crm-api.git"), expected);
        assert_eq!(web_url("https://github.com/empresa/crm-api"), expected);
        assert_eq!(
            web_url("ssh://git@github.com/empresa/crm-api.git"),
            expected
        );
        assert_eq!(
            web_url("https://alan:token@github.com/empresa/crm-api.git"),
            expected
        );
    }

    #[test]
    fn azure_devops() {
        let expected = Some("https://dev.azure.com/empresa/CRM/_git/crm-api".to_string());
        assert_eq!(
            web_url("git@ssh.dev.azure.com:v3/empresa/CRM/crm-api"),
            expected
        );
        assert_eq!(
            web_url("https://empresa@dev.azure.com/empresa/CRM/_git/crm-api"),
            expected
        );
        assert_eq!(
            web_url("ssh://git@ssh.dev.azure.com/v3/empresa/CRM/crm-api"),
            expected
        );
    }

    #[test]
    fn outros_hosts() {
        assert_eq!(
            web_url("git@gitlab.com:grupo/sub/projeto.git").as_deref(),
            Some("https://gitlab.com/grupo/sub/projeto")
        );
        assert_eq!(
            web_url("ssh://git@git.empresa.com:2222/time/repo.git").as_deref(),
            Some("https://git.empresa.com/time/repo")
        );
    }

    #[test]
    fn remotos_sem_pagina() {
        assert_eq!(web_url(r"C:\repos\origin.git"), None);
        assert_eq!(web_url("/srv/git/repo.git"), None);
        assert_eq!(web_url("../origin.git"), None);
        assert_eq!(web_url(""), None);
    }
}
