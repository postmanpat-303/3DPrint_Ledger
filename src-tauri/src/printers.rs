use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{redirect::Policy, Client, Url};
use scraper::{Html, Selector};
use serde::Serialize;
use std::time::Duration;

pub const FLEET: [(&str, &str, &str, &str); 5] = [
    (
        "Snapmaker U1 #1",
        "Snapmaker U1",
        "https://eu.snapmaker.com/products/snapmaker-u1-3d-printer",
        "270 x 270 x 270 mm",
    ),
    (
        "Snapmaker U1 #2",
        "Snapmaker U1",
        "https://eu.snapmaker.com/products/snapmaker-u1-3d-printer",
        "270 x 270 x 270 mm",
    ),
    (
        "Bambu Lab P2S",
        "Bambu Lab P2S",
        "https://eu.store.bambulab.com/en/products/p2s",
        "256 x 256 x 256 mm",
    ),
    (
        "Bambu Lab A1 mini",
        "Bambu Lab A1 mini",
        "https://eu.store.bambulab.com/en/products/a1-mini",
        "180 x 180 x 180 mm",
    ),
    (
        "Anycubic Kobra X",
        "Anycubic Kobra X",
        "https://eu.anycubic.com/products/kobra-x",
        "260 x 260 x 260 mm",
    ),
];

#[derive(Serialize)]
pub struct Preview {
    title: String,
    image: Option<Photo>,
}

#[derive(Serialize)]
struct Photo {
    mime: &'static str,
    data: String,
}

fn manufacturer(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(
            url.host_str(),
            Some(
                "snapmaker.com"
                    | "www.snapmaker.com"
                    | "eu.snapmaker.com"
                    | "shop.snapmaker.com"
                    | "bambulab.com"
                    | "www.bambulab.com"
                    | "eu.store.bambulab.com"
                    | "store.bambulab.com"
                    | "bambulab-eu.myshopify.com"
                    | "anycubic.com"
                    | "www.anycubic.com"
                    | "eu.anycubic.com"
                    | "store.anycubic.com"
            )
        )
}

fn image_host(url: &Url) -> bool {
    manufacturer(url)
        || (url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && url.username().is_empty()
            && url.password().is_none()
            && matches!(
                url.host_str(),
                Some(
                    "cdn.shopify.com"
                        | "cdn.bambulab.com"
                        | "cdn1.bambulab.com"
                        | "public-cdn.bambulab.com"
                        | "store.bblcdn.eu"
                        | "i.shgcdn.com"
                )
            ))
}

async fn download(
    url: Url,
    allowed: fn(&Url) -> bool,
    limit: usize,
) -> Result<(Url, Vec<u8>), String> {
    if !allowed(&url) {
        return Err("That product or photo host is unsupported.".into());
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(Policy::custom(move |attempt| {
            if attempt.previous().len() < 4 && allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|_| "Could not reach the manufacturer.".to_string())?;
    if !response.status().is_success() {
        return Err("The manufacturer did not return a product page.".into());
    }
    let location = response.url().clone();
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Could not read the manufacturer response.".to_string())?
    {
        if bytes.len() + chunk.len() > limit {
            return Err("The manufacturer response was too large.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok((location, bytes))
}

fn metadata(page: &str) -> (String, Option<String>) {
    let document = Html::parse_document(page);
    let meta = Selector::parse("meta[property], meta[name]").unwrap();
    let mut title = None;
    let mut image = None;
    for tag in document.select(&meta) {
        let value = tag.value();
        let name = value.attr("property").or_else(|| value.attr("name"));
        let content = value
            .attr("content")
            .map(str::trim)
            .filter(|s| !s.is_empty());
        match name {
            Some("og:title") if title.is_none() => title = content.map(str::to_owned),
            Some("og:image" | "og:image:secure_url" | "twitter:image") if image.is_none() => {
                image = content.map(str::to_owned)
            }
            _ => {}
        }
    }
    let title = title
        .or_else(|| {
            let selector = Selector::parse("title").unwrap();
            document
                .select(&selector)
                .next()
                .map(|node| node.text().collect::<String>().trim().to_owned())
        })
        .unwrap_or_default();
    (title.chars().take(200).collect(), image)
}

async fn photo(url: Url) -> Option<Photo> {
    let (_, bytes) = download(url, image_host, 5 * 1024 * 1024).await.ok()?;
    let mime = if bytes.starts_with(b"\xff\xd8\xff") {
        "image/jpeg"
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return None;
    };
    Some(Photo {
        mime,
        data: STANDARD.encode(bytes),
    })
}

#[tauri::command]
pub async fn printer_preview(link: String) -> Result<Preview, String> {
    let url =
        Url::parse(link.trim()).map_err(|_| "Enter a valid HTTPS product link.".to_string())?;
    let (page, bytes) = download(url, manufacturer, 3 * 1024 * 1024).await?;
    let (title, image) = metadata(&String::from_utf8_lossy(&bytes));
    if title.is_empty() {
        return Err("No product name was found on the page.".into());
    }
    let image = match image
        .and_then(|source| page.join(&source).ok())
        .map(|mut url| {
            if url.scheme() == "http" {
                let _ = url.set_scheme("https");
            }
            url
        }) {
        Some(url) => photo(url).await,
        None => None,
    };
    Ok(Preview { title, image })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_read_manufacturer_metadata_and_reject_other_hosts() {
        let (title, image) = metadata(
            r#"<title>Store</title><meta content="Printer &amp; kit" property="og:title"><meta property="og:image" content="//cdn.shopify.com/example.png">"#,
        );
        assert_eq!(title, "Printer & kit");
        assert_eq!(image.as_deref(), Some("//cdn.shopify.com/example.png"));
        assert!(FLEET
            .iter()
            .all(|(_, _, url, _)| manufacturer(&Url::parse(url).unwrap())));
        assert!(!manufacturer(
            &Url::parse("https://eu.snapmaker.com.example.org/product").unwrap()
        ));
        assert!(!image_host(
            &Url::parse("https://127.0.0.1/image.jpg").unwrap()
        ));
    }
}
