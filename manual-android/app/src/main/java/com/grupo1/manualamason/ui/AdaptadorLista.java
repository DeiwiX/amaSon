package com.grupo1.manualamason.ui;

import androidx.recyclerview.widget.RecyclerView;

import java.util.ArrayList;

/**
 * Adaptador base de las listas: guarda los elementos en un ArrayList y los sustituye de una vez.
 *
 * @author Grupo 1
 */
public abstract class AdaptadorLista<T, V extends RecyclerView.ViewHolder> extends RecyclerView.Adapter<V> {

    protected final ArrayList<T> elementos = new ArrayList<>();

    /** Cambia todos los elementos de la lista por los nuevos. */
    public void actualizar(ArrayList<T> nuevos) {
        int anteriores = elementos.size();
        elementos.clear();
        notifyItemRangeRemoved(0, anteriores);
        if (nuevos != null) {
            elementos.addAll(nuevos);
        }
        notifyItemRangeInserted(0, elementos.size());
    }

    public T elemento(int posicion) {
        return elementos.get(posicion);
    }

    @Override
    public int getItemCount() {
        return elementos.size();
    }
}
