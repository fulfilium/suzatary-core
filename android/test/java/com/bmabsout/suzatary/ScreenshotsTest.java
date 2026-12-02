/* Run by nix/apk.nix after the build, on a JVM: the window is secure only for a stored "no". */
package com.bmabsout.suzatary;

public final class ScreenshotsTest {

    public static void main(String[] args) {
        check(!Screenshots.secure(null), "a device never asked allows screenshots");
        check(!Screenshots.secure(Boolean.TRUE), "a stored yes allows screenshots");
        check(Screenshots.secure(Boolean.FALSE), "a stored no makes the window secure");
    }

    private static void check(boolean holds, String law) {
        if (!holds) {
            throw new AssertionError(law);
        }
    }
}
