package es.amason.demo

import android.graphics.Color
import android.os.Bundle
import android.view.View
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

// Sustituye a la MainActivity que genera `tauri android init` (gen/ no se sube al repositorio).
class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    val barras = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
    enableEdgeToEdge(barras, barras)
    super.onCreate(savedInstanceState)

    // Deja libre el hueco de las barras del sistema, la cámara y el teclado.
    val raiz = findViewById<View>(android.R.id.content)
    raiz.setBackgroundColor(Color.parseColor("#f3f6fa"))
    ViewCompat.setOnApplyWindowInsetsListener(raiz) { vista, insets ->
      val hueco = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime(),
      )
      vista.setPadding(hueco.left, hueco.top, hueco.right, hueco.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }
}
