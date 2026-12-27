use super::*;
use hopper_host::PrivateFolder;

fn file(n: u64, name: &str, kind: AttachmentType, removed_at: Option<i64>) -> Attachment {
    Attachment {
        id: AttachmentId::mint(n),
        name: name.into(),
        kind,
        size: 2048,
        removed_at,
    }
}

#[test]
fn an_agent_is_told_where_each_file_is_and_what_to_do_when_it_sees_no_image() {
    let files = Attachments::new("/state/attachments".into());
    let text = file(1, "notes.csv", AttachmentType::Text, None);
    let image = file(2, "$(reboot).exe", AttachmentType::Png, None);
    let gone = file(3, "old.png", AttachmentType::Png, Some(9));

    assert_eq!(told(&files, &[]), "");
    let said = told(&files, &[text.clone(), image, gone.clone()]);
    assert!(said.starts_with("\n\n3 files came with this post:\n"));
    assert!(said.contains(
        "\n- \"notes.csv\" (text/plain, 2 KB): /state/attachments/at_0000000000000001.csv\n"
    ));
    assert!(said.contains(
        "\n- \"$(reboot).exe\" (image/png, 2 KB): /state/attachments/at_0000000000000002.png\n"
    ));
    assert!(said.contains("\n- \"old.png\" (image/png, 2 KB): cleared away since"));
    assert!(said.contains("you cannot see images"));

    let said = told(&files, &[text]);
    assert!(said.contains("One file") && !said.contains("you cannot see images"));
    let said = told(&files, &[gone]);
    assert!(said.contains("cleared away") && !said.contains("Open a file"));
}

#[test]
fn a_browser_shows_images_and_saves_the_rest() {
    let how = |name: &str, kind| {
        let value = disposition(&file(1, name, kind, None)).expect("a header");
        value.to_str().expect("text").to_owned()
    };
    assert_eq!(
        how("the böard.png", AttachmentType::Png),
        "inline; filename*=UTF-8''the%20b%C3%B6ard.png"
    );
    assert_eq!(
        how("a;b\"'.html", AttachmentType::Text),
        "attachment; filename*=UTF-8''a%3Bb%22%27.html"
    );
    for kind in AttachmentType::ALL {
        let is_inline = how("x", kind).starts_with("inline");
        assert_eq!(is_inline, kind.is_image(), "{kind:?}");
    }
}

#[test]
fn bytes_that_the_store_does_not_know_go_after_the_same_days() {
    let temporary = PrivateFolder::new().expect("make a folder");
    let folder = temporary.path().to_owned();
    let store = Store::open(&folder.join("hopper.db")).expect("open");
    let files = Attachments::new(folder.join("attachments"));
    let at = now();
    files.clear(&store, 30, at).expect("nothing is there yet");

    let kept = files
        .add(&store, &Caller::Human, "a.txt".into(), b"hello")
        .expect("add");
    let path = files.path(&kept);
    let strays = [
        "at_00000000000000aa.png",
        "at_00000000000000ab.part",
        "mine.txt",
    ]
    .map(|name| folder.join("attachments").join(name));
    for stray in &strays {
        fs::write(stray, "x").expect("write");
    }
    let there = || {
        let strays = strays.iter().map(|path| path.exists());
        (path.exists(), strays.collect::<Vec<_>>())
    };
    const DAY: i64 = 24 * 60 * 60 * 1000;
    files.clear(&store, 30, at).expect("clear");
    assert_eq!(there(), (true, vec![true, true, true]));
    files.clear(&store, 0, at + 90 * DAY).expect("clear");
    // No post took it, so it goes whatever the days are.
    assert_eq!(there(), (false, vec![true, true, true]));
    files.clear(&store, 30, at + 31 * DAY).expect("clear");
    assert_eq!(there(), (false, vec![false, false, true]));
}
