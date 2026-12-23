use kuaibo_core::M3uParser;

#[test]
fn core_library_works() {
    let playlist = "#EXTM3U\n#EXTINF:-1,Test\nhttps://example.com/test.m3u8";

    assert_eq!(M3uParser::parse(playlist).unwrap().len(), 1);
}
