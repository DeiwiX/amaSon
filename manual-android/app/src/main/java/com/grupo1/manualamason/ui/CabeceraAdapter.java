package com.grupo1.manualamason.ui;

import android.text.TextUtils;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ImageView;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.RecyclerView;

import com.grupo1.manualamason.databinding.ItemCabeceraBinding;
import com.grupo1.manualamason.modelo.Cabecera;
import com.grupo1.manualamason.util.Imagenes;

/**
 * Primera fila de una lista: la cabecera de la pantalla. Se combina con otras listas en un ConcatAdapter.
 *
 * @author Grupo 1
 */
public final class CabeceraAdapter extends RecyclerView.Adapter<CabeceraAdapter.Vista> {

    private Cabecera cabecera;

    public void mostrar(Cabecera nueva) {
        boolean habia = cabecera != null;
        cabecera = nueva;
        if (habia) {
            notifyItemChanged(0);
        } else {
            notifyItemInserted(0);
        }
    }

    @NonNull
    @Override
    public Vista onCreateViewHolder(@NonNull ViewGroup padre, int tipo) {
        return new Vista(ItemCabeceraBinding.inflate(LayoutInflater.from(padre.getContext()), padre, false));
    }

    @Override
    public void onBindViewHolder(@NonNull Vista vista, int posicion) {
        vista.pintar(cabecera);
    }

    @Override
    public int getItemCount() {
        return cabecera == null ? 0 : 1;
    }

    static final class Vista extends RecyclerView.ViewHolder {

        private final ImageView imagen;
        private final TextView titulo;
        private final TextView subtitulo;
        private final TextView detalle;
        private final TextView etiqueta;

        Vista(ItemCabeceraBinding binding) {
            super(binding.getRoot());
            imagen = binding.imagen;
            titulo = binding.titulo;
            subtitulo = binding.subtitulo;
            detalle = binding.detalle;
            etiqueta = binding.etiqueta;
        }

        void pintar(Cabecera cabecera) {
            String clave = cabecera.getClaveImagen();
            imagen.setVisibility(clave == null ? View.GONE : View.VISIBLE);
            if (clave != null) {
                imagen.setContentDescription(cabecera.getTextoAlternativo());
                Imagenes.cargar(imagen, clave, itemView.getResources().getDisplayMetrics().widthPixels);
            }
            poner(titulo, cabecera.getTitulo());
            poner(subtitulo, cabecera.getSubtitulo());
            poner(detalle, cabecera.getDetalle());
            poner(etiqueta, cabecera.getEtiqueta());
        }

        private static void poner(TextView vista, String texto) {
            vista.setVisibility(TextUtils.isEmpty(texto) ? View.GONE : View.VISIBLE);
            vista.setText(texto);
        }
    }
}
