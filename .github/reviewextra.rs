#[test]
fn review_ten_minutes() {
    let mut bed=Bed::new();let mut times=0;
    for i in 0..=60 {
        bed.at=1000+i*10000;
        let reason=format!("remote test-{} refused: installed dependencies differ at {} after {} tries; not planned here (whenLost \"not-run\")",i%5,bed.at,i+1);
        bed.vitest(&reason);
        for event in [Event::Tool,Event::Prompt,Event::Stop,Event::Idle] {
            let lines=bed.hook(event);times+=lines.len();
            if !lines.is_empty(){println!("REFUSAL {i} {lines:?}");}
        }
    }
    println!("REFUSAL 61 attempts, 244 cuts, {times} announcements");assert_eq!(times,1);bed.w.close().unwrap();
}
