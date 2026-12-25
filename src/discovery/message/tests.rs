use super::*;

const QUESTION: Question = Question([7; NUMBER_LENGTH]);

fn announcement() -> Announcement {
    Announcement { version: 9, test_port: 5210, access: Access::KeyRequired }
}

#[test]
fn question_and_answer_survive_a_round_trip() {
    assert_eq!(Question::decode(&QUESTION.encode()), Some(QUESTION));
    let answer = announcement().encode(QUESTION);
    assert_eq!(Announcement::decode(&answer, QUESTION), Some(announcement()));
}

#[test]
fn only_the_answer_to_the_own_question_counts() {
    let foreign = announcement().encode(Question([8; NUMBER_LENGTH]));
    assert_eq!(Announcement::decode(&foreign, QUESTION), None);
    assert_eq!(Announcement::decode(&QUESTION.encode(), QUESTION), None);
}

#[test]
fn a_server_ignores_everything_but_questions() {
    let question = QUESTION.encode();
    let too_long = [&question[..], &[0]].concat();
    let answer = announcement().encode(QUESTION);
    for bytes in [&[][..], b"GALD", &question[..31], &too_long, &[0; MESSAGE_LENGTH], &answer] {
        assert_eq!(Question::decode(bytes), None);
    }
}
