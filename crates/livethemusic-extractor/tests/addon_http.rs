#![cfg(windows)]

use livethemusic_extractor::{
    addon::{AddonIntent, AddonQuality},
    addon_client::AddonClient,
};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};

fn read_request(stream: &mut TcpStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("set fixture read timeout");
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 1024];
    loop {
        let read = stream.read(&mut chunk).expect("read HTTP request");
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read]);
        if bytes.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }
    String::from_utf8(bytes).expect("HTTP request headers are UTF-8")
}

fn respond(stream: &mut TcpStream, body: &str) {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
    .expect("write fixture response");
    stream.flush().expect("flush fixture response");
}

#[test]
fn windows_transport_connects_manifest_search_and_stream_with_legacy_headers() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local add-on fixture");
    let address = listener.local_addr().expect("read fixture address");
    let server = thread::spawn(move || {
        let bodies = [
            r#"{"id":"fixture-addon","name":"Fixture Add-on","version":"1.2.3","resources":["search","stream"],"root":"/"}"#,
            r#"[{"id":"track-42","title":"Cure For Me","artist":"AURORA","album":"The Gods We Can Touch","duration":202,"format":"flac","audioQuality":"HI_RES_LOSSLESS","audioModes":["STEREO"]}]"#,
            r#"{"url":"https://cdn.example/audio.flac","dataUrl":"https://cdn.example/audio.flac","format":"flac","codec":"flac","quality":"HI_RES_LOSSLESS","sampleRate":96000,"bitDepth":24,"encrypted":false}"#,
        ];
        let mut requests = Vec::new();
        for body in bodies {
            let (mut stream, _) = listener.accept().expect("accept add-on request");
            requests.push(read_request(&mut stream));
            respond(&mut stream, body);
        }
        requests
    });

    let base_url = format!("http://{address}/a/fixture-token/manifest.json");
    let client = AddonClient::new(&base_url, None).expect("construct add-on client");

    let manifest = client.manifest().expect("manifest endpoint should connect");
    assert_eq!(manifest.name.as_deref(), Some("Fixture Add-on"));

    let tracks = client
        .search("Cure For Me", AddonQuality::Pcm24_192, false)
        .expect("search endpoint should return tracks");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].id, "track-42");

    let stream = client
        .stream("track-42", AddonQuality::Pcm24_192, true)
        .expect("stream endpoint should return a locator");
    assert_eq!(stream.bit_depth, Some(24));
    assert_eq!(stream.sample_rate, Some(96_000.0));

    let requests = server.join().expect("fixture server should finish");
    assert!(requests[0].starts_with("GET /a/fixture-token/manifest.json HTTP/"));
    assert!(
        requests[1].starts_with(
            "GET /a/fixture-token/search?q=Cure+For+Me&quality=hi_res&atmos=none HTTP/"
        )
    );
    assert!(
        requests[2]
            .starts_with("GET /a/fixture-token/stream/track-42?quality=hi_res&atmos=auto HTTP/")
    );

    for request in &requests {
        assert!(request.to_ascii_lowercase().contains("x-lw-ts:"));
        assert!(request.to_ascii_lowercase().contains("x-lw-sign:"));
    }
    assert!(requests[2].contains("X-LW-Intent: stream"));
    assert!(requests[2].contains("User-Agent: LastWave-Player/1.0"));
}

#[test]
fn windows_health_falls_back_to_test_search_when_manifest_is_unavailable() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local add-on fixture");
    let address = listener.local_addr().expect("read fixture address");
    let server = thread::spawn(move || {
        let (mut manifest_request, _) = listener.accept().expect("accept manifest request");
        let manifest = read_request(&mut manifest_request);
        let body = r#"{"error":"manifest route unavailable"}"#;
        write!(
            manifest_request,
            "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .expect("write manifest 404");
        manifest_request.flush().expect("flush manifest 404");

        let (mut search_request, _) = listener.accept().expect("accept search probe");
        let search = read_request(&mut search_request);
        respond(&mut search_request, r#"{"tracks":[]}"#);
        (manifest, search)
    });

    let base_url = format!("http://{address}/a/fixture-token");
    let client = AddonClient::new(&base_url, None).expect("construct add-on client");
    let health = client.health();
    assert!(health.connected);
    assert_eq!(health.message, "Connected (search active)");
    assert!(health.manifest.is_none());

    let (manifest, search) = server.join().expect("fixture server should finish");
    assert!(manifest.starts_with("GET /a/fixture-token/manifest.json HTTP/"));
    assert!(
        search.starts_with("GET /a/fixture-token/search?q=test&quality=lossless&atmos=none HTTP/")
    );
    assert!(manifest.to_ascii_lowercase().contains("x-lw-sign:"));
    assert!(search.to_ascii_lowercase().contains("x-lw-sign:"));
}

#[test]
fn windows_transport_downloads_signed_media_from_the_addon_host() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local media fixture");
    let address = listener.local_addr().expect("read fixture address");
    let payload = b"fixture-audio-bytes-flac";
    let server_payload = payload.to_vec();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept media request");
        let request = read_request(&mut stream);
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: audio/flac\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            server_payload.len()
        )
        .expect("write media response headers");
        stream
            .write_all(&server_payload)
            .expect("write media payload");
        stream.flush().expect("flush media response");
        request
    });

    let base_url = format!("http://{address}/a/fixture-token");
    let client = AddonClient::new(&base_url, None).expect("construct add-on client");
    let media_url = format!("http://{address}/a/fixture-token/media.flac");
    let downloaded = client
        .download_media(&media_url, Some("flac"), AddonIntent::Stream)
        .expect("signed media URL should download");
    assert_eq!(
        fs::read(&downloaded).expect("read downloaded media"),
        payload
    );

    let request = server.join().expect("media fixture server should finish");
    assert!(request.starts_with("GET /a/fixture-token/media.flac HTTP/"));
    assert!(request.to_ascii_lowercase().contains("x-lw-ts:"));
    assert!(request.to_ascii_lowercase().contains("x-lw-sign:"));
    assert!(request.contains("X-LW-Intent: stream"));
    assert!(request.contains("User-Agent: LastWave-Player/1.0"));
    fs::remove_file(downloaded).expect("remove temporary fixture media");
}
