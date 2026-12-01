//! 需要网络的冒烟测试：默认 `#[ignore]`，用 `cargo test -p tapmc-http -- --ignored` 跑。

#[tokio::test]
#[ignore = "需要网络"]
async fn resolver_returns_v4_first_for_real_host() {
    use reqwest::dns::Resolve;
    let name: reqwest::dns::Name = "meta.legacyfabric.net".parse().expect("名字");
    let addrs: Vec<_> = tapmc_http::Ipv4First
        .resolve(name)
        .await
        .expect("解析")
        .collect();
    eprintln!("解析结果：{addrs:?}");
    assert!(
        addrs.iter().any(std::net::SocketAddr::is_ipv4),
        "应含 v4：{addrs:?}"
    );
}

#[tokio::test]
#[ignore = "需要网络"]
async fn plain_client_reads_legacy_body() {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .expect("默认客户端");
    let url = "https://meta.legacyfabric.net/v2/versions/loader/1.8.9";
    let response = client.get(url).send().await.expect("请求");
    eprintln!(
        "plain status={} version={:?}",
        response.status(),
        response.version()
    );
    let body = response.text().await.map(|b| b.len());
    eprintln!("plain body len={body:?}");
}

#[tokio::test]
#[ignore = "需要网络"]
async fn isolate_ua_vs_resolver() {
    let url = "https://meta.legacyfabric.net/v2/versions/loader/1.8.9";

    // (a) 默认客户端 + 我们的 UA
    let ua_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(tapmc_http::USER_AGENT)
        .build()
        .expect("客户端");
    let started = std::time::Instant::now();
    let body = ua_client
        .get(url)
        .send()
        .await
        .expect("请求")
        .text()
        .await
        .map(|b| b.len());
    eprintln!("(a) 默认客户端+UA: {:?} in {:?}", body, started.elapsed());

    // (b) 默认解析 + 我们的 UA + 我们的超时
    let started = std::time::Instant::now();
    let body = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(tapmc_http::USER_AGENT)
        .http1_only()
        .build()
        .expect("客户端")
        .get(url)
        .send()
        .await
        .expect("请求")
        .text()
        .await
        .map(|b| b.len());
    eprintln!("(b) 默认+UA+http1: {:?} in {:?}", body, started.elapsed());

    // (c) 我们的客户端
    let started = std::time::Instant::now();
    let body = tapmc_http::shared()
        .get(url)
        .send()
        .await
        .expect("请求")
        .text()
        .await
        .map(|b| b.len());
    eprintln!("(c) tapmc_http: {:?} in {:?}", body, started.elapsed());
}

#[tokio::test]
#[ignore = "需要网络"]
async fn which_user_agent_survives() {
    let url = "https://meta.legacyfabric.net/v2/versions/loader/1.8.9";
    for ua in [
        "TapMC/0.0.1 (Minecraft launcher)",
        "TapMC/0.0.1",
        "TapMC/0.0.1 (https://github.com/ntars/TapMC)",
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) TapMC/0.0.1",
    ] {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .user_agent(ua)
            .build()
            .expect("客户端");
        let started = std::time::Instant::now();
        let result = match client.get(url).send().await {
            Ok(response) => format!(
                "{:?} len={:?}",
                response.status(),
                response
                    .text()
                    .await
                    .map(|b| b.len())
                    .map_err(|e| e.to_string())
            ),
            Err(err) => format!("ERR {err}"),
        };
        eprintln!("UA {ua:?} -> {result} in {:?}", started.elapsed());
    }
}

#[tokio::test]
#[ignore = "需要网络"]
async fn custom_client_reaches_plain_site() {
    let client = tapmc_http::client(std::time::Duration::from_secs(20));
    let response = client.get("https://example.com/").send().await;
    eprintln!(
        "example.com: {:?}",
        response.map(|r| r.status().to_string())
    );
}

#[tokio::test]
#[ignore = "需要网络"]
async fn reaches_legacy_fabric_meta() {
    let client = tapmc_http::shared();
    let url = "https://meta.legacyfabric.net/v2/versions/loader/1.8.9";
    let response = client.get(url).send().await;
    match response {
        Ok(response) => {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            eprintln!("status={status} len={}", body.len());
            assert!(status.is_success(), "状态 {status}");
            assert!(
                body.contains("loader"),
                "响应体不像元数据：{}",
                &body[..body.len().min(200)]
            );
        }
        Err(err) => {
            let mut chain = String::new();
            let mut source: Option<&(dyn std::error::Error + 'static)> = Some(&err);
            while let Some(current) = source {
                chain.push_str(&format!(" <- {current}"));
                source = current.source();
            }
            let plain = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .expect("默认客户端");
            let plain_result = plain.get(url).send().await.map(|r| r.status().to_string());
            panic!("请求失败：{chain}\n默认客户端（不换解析器）：{plain_result:?}");
        }
    }
}
