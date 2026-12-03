package studio.gamedesign.workspace

import android.os.Bundle
import android.webkit.WebView
import android.view.View
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    // The canvas handles its own pan and pinch gestures.
    webView.settings.setSupportZoom(false)
    webView.settings.builtInZoomControls = false
    webView.overScrollMode = View.OVER_SCROLL_NEVER
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    val content = findViewById<android.view.View>(android.R.id.content)
    androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val safe = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.systemBars() or
        androidx.core.view.WindowInsetsCompat.Type.displayCutout())
      view.setPadding(safe.left, safe.top, safe.right, safe.bottom)
      insets
    }
    androidx.core.view.ViewCompat.requestApplyInsets(content)
  }
}
