// Part of ToysRust. MIT license.
using System;
using System.Runtime.CompilerServices;

namespace ManagedCommon
{
    /// <summary>PowerToys' log, for the few plugins that write to it: only a debugger sees it.</summary>
    public static class Logger
    {
        public static void InitializeLogger(string applicationLogPath, bool isLocalLow = false)
        {
        }

        // The short ones are what plugins made with an older PowerToys look for.
        public static void LogError(string message) => Write(message);

        public static void LogError(string message, Exception ex) => Write(message + ex);

        public static void LogError(string message, [CallerMemberName] string memberName = "", [CallerFilePath] string sourceFilePath = "", [CallerLineNumber] int sourceLineNumber = 0) => Write(message);

        public static void LogError(string message, Exception ex, [CallerMemberName] string memberName = "", [CallerFilePath] string sourceFilePath = "", [CallerLineNumber] int sourceLineNumber = 0) => Write(message + ex);

        public static void LogWarning(string message, [CallerMemberName] string memberName = "", [CallerFilePath] string sourceFilePath = "", [CallerLineNumber] int sourceLineNumber = 0) => Write(message);

        public static void LogInfo(string message, [CallerMemberName] string memberName = "", [CallerFilePath] string sourceFilePath = "", [CallerLineNumber] int sourceLineNumber = 0) => Write(message);

        public static void LogDebug(string message, [CallerMemberName] string memberName = "", [CallerFilePath] string sourceFilePath = "", [CallerLineNumber] int sourceLineNumber = 0) => Write(message);

        public static void LogTrace([CallerMemberName] string memberName = "", [CallerFilePath] string sourceFilePath = "", [CallerLineNumber] int sourceLineNumber = 0)
        {
        }

        private static void Write(string message) => System.Diagnostics.Trace.WriteLine(message);
    }
}
