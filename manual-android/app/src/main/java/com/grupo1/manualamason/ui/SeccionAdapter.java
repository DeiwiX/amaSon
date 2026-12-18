package com.grupo1.manualamason.ui;

import android.text.TextUtils;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;

import androidx.annotation.NonNull;
import androidx.recyclerview.widget.RecyclerView;

import com.grupo1.manualamason.databinding.ItemSeccionBinding;
import com.grupo1.manualamason.datos.Textos;
import com.grupo1.manualamason.modelo.Seccion;

/**
 * Lista de apartados de un capítulo y resultados de la búsqueda.
 *
 * @author Grupo 1
 */
public final class SeccionAdapter extends AdaptadorLista<Seccion, SeccionAdapter.Vista> {

    private final Textos textos;
    private final AlPulsar<Seccion> alPulsar;

    public SeccionAdapter(Textos textos, AlPulsar<Seccion> alPulsar) {
        this.textos = textos;
        this.alPulsar = alPulsar;
    }

    @NonNull
    @Override
    public Vista onCreateViewHolder(@NonNull ViewGroup padre, int tipo) {
        Vista vista = new Vista(ItemSeccionBinding.inflate(LayoutInflater.from(padre.getContext()), padre, false));
        vista.itemView.setOnClickListener(v -> {
            int posicion = vista.getBindingAdapterPosition();
            if (posicion != RecyclerView.NO_POSITION) {
                alPulsar.pulsado(elemento(posicion));
            }
        });
        return vista;
    }

    @Override
    public void onBindViewHolder(@NonNull Vista vista, int posicion) {
        vista.pintar(elemento(posicion), textos);
    }

    static final class Vista extends RecyclerView.ViewHolder {

        private final TextView contexto;
        private final TextView titulo;
        private final TextView extracto;
        private final TextView etiqueta;

        Vista(ItemSeccionBinding binding) {
            super(binding.getRoot());
            contexto = binding.contexto;
            titulo = binding.titulo;
            extracto = binding.extracto;
            etiqueta = binding.etiqueta;
        }

        void pintar(Seccion seccion, Textos textos) {
            String capitulo = seccion.getClaveCapitulo();
            poner(contexto, capitulo == null ? null : textos.t(capitulo));
            titulo.setText(textos.t(seccion.getClaveTitulo()));
            poner(extracto, seccion.getExtracto());
            poner(etiqueta, seccion.isProvisional() ? textos.t("comun_provisional") : null);
        }

        private static void poner(TextView vista, String texto) {
            vista.setVisibility(TextUtils.isEmpty(texto) ? View.GONE : View.VISIBLE);
            vista.setText(texto);
        }
    }
}
