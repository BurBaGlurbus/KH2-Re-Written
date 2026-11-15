package io.github.kh2rewritten;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;

/**
 * A system-styled question for the app's native code (source/android/src/lib.rs), which runs on a
 * thread of its own and cannot make a dialog there: show() puts the dialog up on the activity's UI
 * thread, and the native code polls answer() each frame. tools/Build-Android.ps1 compiles this
 * into the APK's classes.dex.
 */
public final class Prompt {
    /** 0 while the dialog is up (or none was shown), 1 the first button, 2 the second. */
    private static volatile int answer;

    private Prompt() {}

    /** Shows the dialog; {@code no} may be null for a single button. */
    public static void show(
            final Activity activity,
            final String title,
            final String message,
            final String yes,
            final String no) {
        answer = 0;
        activity.runOnUiThread(
                new Runnable() {
                    @Override
                    public void run() {
                        AlertDialog.Builder builder =
                                new AlertDialog.Builder(
                                        activity, android.R.style.Theme_DeviceDefault_Dialog_Alert);
                        builder.setTitle(title);
                        builder.setMessage(message);
                        builder.setCancelable(false);
                        builder.setPositiveButton(yes, pressed(1));
                        if (no != null) {
                            builder.setNegativeButton(no, pressed(2));
                        }
                        builder.show();
                    }
                });
    }

    public static int answer() {
        return answer;
    }

    private static DialogInterface.OnClickListener pressed(final int which) {
        return new DialogInterface.OnClickListener() {
            @Override
            public void onClick(DialogInterface dialog, int button) {
                answer = which;
            }
        };
    }
}
