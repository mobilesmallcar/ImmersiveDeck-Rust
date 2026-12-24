import os
import sys
import tempfile
import unittest

SCRIPTS_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "scripts"))
if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)


class CyberusGuardianWatchdogTests(unittest.TestCase):
    def test_guardian_restores_taskbar_and_respawns_when_process_missing_and_not_manually_quit(self):
        import cyberus_guardian as cg

        with tempfile.TemporaryDirectory() as tmp:
            events = []
            state = {"running_pids": []}

            def fake_find_pids():
                return list(state["running_pids"])

            def fake_restore_taskbar():
                events.append("restore_taskbar")

            def fake_launch():
                events.append("launch_deck")
                state["running_pids"] = [99999]
                return True

            action = cg.guardian_step(
                data_dir=tmp,
                find_pids_fn=fake_find_pids,
                restore_taskbar_fn=fake_restore_taskbar,
                launch_fn=fake_launch,
                grace_sleep_fn=lambda _s: events.append("grace_wait"),
            )
            self.assertEqual(action, "respawned")
            # Must restore taskbar IMMEDIATELY before grace wait, then launch!
            self.assertEqual(events, ["restore_taskbar", "grace_wait", "launch_deck"])

    def test_guardian_respects_manual_quit_flag_while_keeping_taskbar_visible(self):
        import cyberus_guardian as cg

        with tempfile.TemporaryDirectory() as tmp:
            flag = os.path.join(tmp, "manual_quit.flag")
            with open(flag, "w", encoding="utf-8") as f:
                f.write("1")

            events = []
            action = cg.guardian_step(
                data_dir=tmp,
                find_pids_fn=lambda: [],
                restore_taskbar_fn=lambda: events.append("restore_taskbar"),
                launch_fn=lambda: events.append("launch_deck") or True,
                grace_sleep_fn=lambda _s: events.append("grace_wait"),
            )
            self.assertEqual(action, "manual_quit_paused")
            self.assertIn("restore_taskbar", events)
            self.assertNotIn("launch_deck", events)

    def test_guardian_clears_stale_manual_quit_flag_once_app_is_running_again(self):
        import cyberus_guardian as cg

        with tempfile.TemporaryDirectory() as tmp:
            flag = os.path.join(tmp, "manual_quit.flag")
            with open(flag, "w", encoding="utf-8") as f:
                f.write("1")

            action = cg.guardian_step(
                data_dir=tmp,
                find_pids_fn=lambda: [12345],
                restore_taskbar_fn=lambda: None,
                launch_fn=lambda: True,
                grace_sleep_fn=lambda _s: None,
                wait_pid_fn=lambda _pid: None,
            )
            self.assertEqual(action, "alive")
            self.assertFalse(os.path.exists(flag), "Guardian should auto-clear stale manual_quit.flag once running!")

    def test_guardian_skips_duplicate_launch_if_restarted_during_hot_deploy_grace_window(self):
        import cyberus_guardian as cg

        with tempfile.TemporaryDirectory() as tmp:
            state = {"pids": []}
            events = []

            def fake_grace(_sec):
                events.append("grace_wait")
                # Hot-deploy script restarts ImmersiveDeck during the 2.2s grace window
                state["pids"] = [77777]

            action = cg.guardian_step(
                data_dir=tmp,
                find_pids_fn=lambda: list(state["pids"]),
                restore_taskbar_fn=lambda: events.append("restore_taskbar"),
                launch_fn=lambda: events.append("launch_deck") or True,
                grace_sleep_fn=fake_grace,
            )
            self.assertEqual(action, "recovered_during_grace")
            self.assertEqual(events, ["restore_taskbar", "grace_wait"])

    def test_guardian_clears_manual_quit_flag_from_previous_boot_and_autostarts(self):
        import time
        import cyberus_guardian as cg

        with tempfile.TemporaryDirectory() as tmp:
            flag = os.path.join(tmp, "manual_quit.flag")
            with open(flag, "w", encoding="utf-8") as f:
                f.write("1")
            now = time.time()
            # Simulate flag written 1 hour before Windows rebooted
            os.utime(flag, (now - 3600, now - 3600))

            events = []
            action = cg.guardian_step(
                data_dir=tmp,
                find_pids_fn=lambda: [],
                restore_taskbar_fn=lambda: events.append("restore_taskbar"),
                launch_fn=lambda: events.append("launch_deck") or True,
                grace_sleep_fn=lambda _s: events.append("grace_wait"),
                boot_time_fn=lambda: now - 30.0,
            )
            self.assertEqual(action, "respawned")
            self.assertFalse(os.path.exists(flag), "Stale pre-boot manual_quit.flag must be deleted after reboot!")
            self.assertEqual(events, ["restore_taskbar", "grace_wait", "launch_deck"])


if __name__ == "__main__":
    unittest.main()
