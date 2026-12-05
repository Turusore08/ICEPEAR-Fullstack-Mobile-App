# Keep all Dioxus/Wry JNI and WebView bridge classes intact under R8 release shrinking.
-keep class dev.dioxus.main.** { *; }
-keep class com.icepear.ielts.BuildConfig { *; }
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod
