// 自动升级：查询 GitHub Releases → 下载新版 exe → 退出后替换并重启。
// 更新源仓库：https://github.com/akai-2015/library-system
use serde::Deserialize;
use std::io::Read;
use std::path::PathBuf;

pub const OWNER: &str = "akai-2015";
pub const REPO: &str = "library-system";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Default)]
pub struct Release {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub url: String,
    pub page: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    body: Option<String>,
    html_url: String,
    draft: Option<bool>,
    prerelease: Option<bool>,
    assets: Vec<ApiAsset>,
}

pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let t = s.trim().trim_start_matches(['v', 'V']);
    let core = t.split(['-', '+']).next().unwrap_or(t);
    let mut it = core.split('.');
    let a = it.next()?.parse::<u64>().ok()?;
    let b = it.next().unwrap_or("0").parse::<u64>().unwrap_or(0);
    let c = it.next().unwrap_or("0").parse::<u64>().unwrap_or(0);
    Some((a, b, c))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(8))
        .timeout_read(std::time::Duration::from_secs(30))
        .user_agent(&format!("library-system-updater/{}", CURRENT))
        .build()
}

/// 查最新版；返回 Ok(None) 表示已是最新（或仓库还没有任何 Release）。
pub fn check() -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{OWNER}/{REPO}/releases/latest");
    let resp = agent()
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call();
    let text = match resp {
        Ok(r) => r.into_string().map_err(|e| format!("读取响应失败：{e}"))?,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(ureq::Error::Status(code, _)) => return Err(format!("GitHub 返回 HTTP {code}")),
        Err(e) => return Err(format!("网络请求失败：{e}")),
    };
    let api: ApiRelease =
        serde_json::from_str(&text).map_err(|e| format!("解析 Release 失败：{e}"))?;
    if api.draft.unwrap_or(false) || api.prerelease.unwrap_or(false) {
        return Ok(None);
    }
    let cur = parse_version(CURRENT).unwrap_or((0, 0, 0));
    let new = match parse_version(&api.tag_name) {
        Some(v) => v,
        None => return Err(format!("版本号无法解析：{}", api.tag_name)),
    };
    if new <= cur {
        return Ok(None);
    }
    let asset = api
        .assets
        .iter()
        .find(|a| a.name.to_lowercase().ends_with(".exe"))
        .ok_or("该 Release 里没有找到 .exe 安装包")?;
    Ok(Some(Release {
        version: format!("{}.{}.{}", new.0, new.1, new.2),
        tag: api.tag_name.clone(),
        notes: api.body.unwrap_or_default(),
        url: asset.browser_download_url.clone(),
        page: api.html_url,
        size: asset.size,
    }))
}

/// 下载新版并替换自身：写一个等待脚本 → 拉起脚本 → 本进程退出。
pub fn download_and_apply(rel: &Release) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("取当前程序路径失败：{e}"))?;
    let dir = std::env::temp_dir().join("library-system-update");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let new_exe = dir.join("library-system-new.exe");

    // 下载：先直连 GitHub，国内网络常被阻断，再依次走加速镜像
    const MIRRORS: [&str; 4] = [
        "",
        "https://gh-proxy.com/",
        "https://ghproxy.net/",
        "https://gh.llkk.cc/",
    ];
    let mut buf: Vec<u8> = Vec::new();
    let mut last_err = String::from("没有可用的下载地址");
    for prefix in MIRRORS {
        let url = format!("{prefix}{}", rel.url);
        match agent().get(&url).call() {
            Ok(resp) => {
                let mut cand: Vec<u8> = Vec::with_capacity(rel.size.max(1024) as usize);
                match resp.into_reader().read_to_end(&mut cand) {
                    Ok(_) if cand.len() as u64 >= 512 * 1024 => {
                        buf = cand;
                        break;
                    }
                    Ok(_) => last_err = format!("安装包异常（仅 {} 字节）", cand.len()),
                    Err(e) => last_err = format!("下载中断：{e}"),
                }
            }
            Err(e) => last_err = format!("{e}"),
        }
    }
    if buf.is_empty() {
        return Err(format!("下载失败：{last_err}"));
    }
    std::fs::write(&new_exe, &buf).map_err(|e| format!("写入安装包失败：{e}"))?;

    // 用 PowerShell 做替换：等旧进程退出 → 覆盖 → 重启 → 清理
    let ps1 = dir.join("apply-update.ps1");
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$target = '{target}'
$new = '{new}'
Start-Sleep -Seconds 2
$ok = $false
for ($i = 0; $i -lt 40; $i++) {{
  try {{
    Copy-Item -LiteralPath $new -Destination $target -Force
    $ok = $true
    break
  }} catch {{
    Start-Sleep -Milliseconds 800
  }}
}}
if ($ok) {{
  Start-Sleep -Milliseconds 500
  Start-Process -FilePath $target
}}
Remove-Item -LiteralPath $new -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue
"#,
        target = exe.display(),
        new = new_exe.display()
    );
    // PowerShell 5.1 读中文路径需要 BOM
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    std::fs::write(&ps1, bytes).map_err(|e| format!("写入升级脚本失败：{e}"))?;

    std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(&ps1)
        .spawn()
        .map_err(|e| format!("启动升级脚本失败：{e}"))?;
    Ok(())
}

pub fn update_dir() -> PathBuf {
    std::env::temp_dir().join("library-system-update")
}
