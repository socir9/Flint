package dev.flint

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTextInput
import org.junit.Rule
import org.junit.Test

/** Real FlintActivity lifecycle: a configuration change must keep the login draft. */
class ActivityRecreationTest {
    @get:Rule val compose = createAndroidComposeRule<FlintActivity>()

    @Test
    fun recreationKeepsTheLoginDraft() {
        compose.onAllNodes(hasSetTextAction())[0].performTextInput("draft-user")
        compose.waitForIdle()
        compose.activityRule.scenario.recreate()
        compose.waitForIdle()
        compose.onNodeWithText("draft-user").assertIsDisplayed()
        println("MEDIA_LIFECYCLE activity_recreated login_draft=kept")
    }
}
