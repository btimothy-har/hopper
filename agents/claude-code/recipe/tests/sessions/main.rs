//! Real Claude Code in a terminal. Its model is a stand-in, so it costs nothing.
//!
//! Skipped where Claude Code is not installed. `HOPPER_REQUIRE_CLAUDE_CODE=1` makes that a failure instead.

mod own;
mod server;
mod support;

/// The contract that every engine is held to, but for two tests of what a post does after Escape. Claude Code takes none
/// then until somebody has typed. `own.rs` has what happens instead.
mod contract {
    hopper_fake_engine::contract_tests!(crate::support::claude_code:
        a_session_says_which_conversation_it_is,
        an_idle_agent_takes_a_post_and_answers,
        a_post_joins_the_turn_that_runs,
        posts_are_taken_in_order,
        a_tool_call_reaches_the_server_and_its_answer_the_agent,
        a_subagent_is_told_apart,
        a_lost_answer_is_asked_for_again,
        a_server_that_restarts_loses_nothing,
        a_resumed_session_takes_no_post_twice,
        a_killed_session_takes_the_post_it_never_saw,
        a_shortened_conversation_gets_its_reminder,
        a_session_that_goes_on_is_told_where_it_stands,
        a_person_can_type_at_the_terminal,
        a_post_that_joins_a_typed_turn_is_read_in_it,
        what_was_stopped_goes_on_with_what_a_person_types,
        an_ended_session_goes_quiet,
        a_transcript_is_read_in_pages,
        the_named_file_has_the_conversation,
        one_question_gets_an_answer_that_fits,
    );
}
