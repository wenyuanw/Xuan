// Keep real-photo benchmarks off the interactive desktop. The test owns
// a short-lived desktop object and never switches the user's desktop.
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace XuanNativeTests {
    public sealed class BenchDesktop : SafeHandleZeroOrMinusOneIsInvalid {
        [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
        struct StartupInfo {
            public int size;
            public IntPtr reserved;
            public string desktop;
            public IntPtr title;
            public int x, y, width, height, cols, rows, fill, flags;
            public short show, reservedSize;
            public IntPtr reserved2, stdin, stdout, stderr;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct ProcessInfo {
            public IntPtr process, thread;
            public int pid, tid;
        }
        [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
        static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr mode,
            int flags, int access, IntPtr security);
        [DllImport("user32.dll")]
        static extern bool CloseDesktop(IntPtr desktop);
        [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
        static extern bool CreateProcess(string app, StringBuilder command,
            IntPtr processSecurity, IntPtr threadSecurity, bool inherit, int flags,
            IntPtr environment, string directory, ref StartupInfo startup, out ProcessInfo info);
        [DllImport("kernel32.dll")]
        static extern bool CloseHandle(IntPtr handle);

        readonly string name = "XuanBench-" + Guid.NewGuid().ToString("N");
        public BenchDesktop() : base(true) {
            // Read / write desktop objects, create windows and menus, enumerate.
            // No right to switch the input desktop is requested.
            SetHandle(CreateDesktop(name, IntPtr.Zero, IntPtr.Zero, 0,
                0x01 | 0x02 | 0x04 | 0x40 | 0x80, IntPtr.Zero));
            if (IsInvalid) throw new Win32Exception(Marshal.GetLastWin32Error());
        }
        protected override bool ReleaseHandle() { return CloseDesktop(handle); }

        public Process StartViewer(string exe, string album) {
            if (IsClosed || IsInvalid) throw new ObjectDisposedException("BenchDesktop");
            if (Path.GetFileName(exe) != "Xuan-profile.exe" ||
                Environment.GetEnvironmentVariable("XUAN_PROFILE") != "1")
                throw new InvalidOperationException("Expected the isolated benchmark executable");
            var command = new StringBuilder("\"" + exe + "\"");
            if (!String.IsNullOrEmpty(album)) {
                // Avoid a trailing backslash consuming the closing quote.
                var folder = Path.Combine(Path.GetFullPath(album), ".");
                command.Append(" \"" + folder + "\"");
            } else {
                // Only the generated fixtures may test a no-argument restart.
                var expected = Path.Combine(Path.GetDirectoryName(exe), "State");
                if (!Directory.Exists(expected) || !String.Equals(expected,
                    Environment.GetEnvironmentVariable("LOCALAPPDATA"), StringComparison.OrdinalIgnoreCase))
                    throw new InvalidOperationException("Expected an isolated fixture profile");
            }
            var startup = new StartupInfo {
                size = Marshal.SizeOf(typeof(StartupInfo)), desktop = name,
                flags = 1, show = 0 // STARTF_USESHOWWINDOW, SW_HIDE
            };
            ProcessInfo info;
            if (!CreateProcess(exe, command, IntPtr.Zero, IntPtr.Zero, false, 0,
                IntPtr.Zero, Path.GetDirectoryName(exe), ref startup, out info))
                throw new Win32Exception(Marshal.GetLastWin32Error());
            try {
                var child = Process.GetProcessById(info.pid);
                // Keep the process object available for the final exit code.
                var retained = child.Handle;
                return child;
            } finally {
                CloseHandle(info.thread);
                CloseHandle(info.process);
            }
        }
    }
}
